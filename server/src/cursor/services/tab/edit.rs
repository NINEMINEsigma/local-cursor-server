//! Builds bounded editor context and validates model-proposed line replacements.
use super::{
    context::{utf16_offset, Snapshot},
    protocol as wire,
};
use crate::{Error, Result};
use serde::Deserialize;
use serde_json::{json, Value};

pub struct EditContext {
    pub input: String,
    lines: Vec<String>,
    start_line: i32,
    cursor_line: i32,
    line_ending: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposedEdit {
    start_line: i32,
    end_line: i32,
    text: String,
}

pub struct Edit {
    pub start_line: i32,
    pub end_line: i32,
    pub text: String,
}

impl EditContext {
    pub fn new(
        request: &wire::CompletionRequest,
        snapshot: &Snapshot,
        prediction: bool,
    ) -> Result<Self> {
        let file = request
            .current_file
            .as_ref()
            .ok_or_else(|| Error::Protocol("TAB current_file is required".into()))?;
        let cursor = file
            .cursor_position
            .as_ref()
            .ok_or_else(|| Error::Protocol("TAB cursor_position is required".into()))?;
        let all_lines: Vec<_> = snapshot
            .contents
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .collect();
        if snapshot
            .start_line
            .checked_add(all_lines.len() as i32)
            .is_none()
        {
            return Err(Error::Protocol("TAB document line range overflows".into()));
        }
        let cursor_index = usize::try_from(cursor.line)
            .map_err(|_| Error::Protocol("negative TAB cursor line".into()))?;
        let current = all_lines
            .get(cursor_index)
            .ok_or_else(|| Error::Protocol("TAB cursor is outside the document".into()))?;
        let column = usize::try_from(cursor.column)
            .map_err(|_| Error::Protocol("negative TAB cursor column".into()))?;
        if utf16_offset(current, column).is_none() || current.len() > 16_000 {
            return Err(Error::Protocol(
                "TAB cursor column or line length is invalid".into(),
            ));
        }
        // Keep complete lines, expanding around the cursor within a byte budget.
        let mut first = cursor_index;
        let mut last = cursor_index;
        let mut bytes = current.len();
        for distance in 1..=40 {
            if let Some(index) = cursor_index.checked_sub(distance) {
                if first == index + 1 && bytes + all_lines[index].len() <= 32_000 {
                    first = index;
                    bytes += all_lines[index].len();
                }
            }
            let index = cursor_index + distance;
            if index < all_lines.len()
                && last + 1 == index
                && bytes + all_lines[index].len() <= 32_000
            {
                last = index;
                bytes += all_lines[index].len();
            }
        }
        let start_line = snapshot.start_line + first as i32;
        let cursor_line = snapshot.start_line + cursor_index as i32;
        let lines: Vec<String> = all_lines[first..=last]
            .iter()
            .map(|line| (*line).to_owned())
            .collect();
        let numbered: Vec<_> = lines
            .iter()
            .enumerate()
            .map(|(offset, text)| json!({"line": start_line + offset as i32, "text": text}))
            .collect();
        let mut history_budget = 6_000;
        let mut history = Vec::new();
        for diff in request.diff_history.iter().rev().take(8) {
            history.push(json!({"path": file.relative_workspace_path, "diff": take_text(diff, &mut history_budget)}));
        }
        for item in request
            .file_diff_histories
            .iter()
            .chain(&request.merged_diff_histories)
            .take(8)
        {
            for diff in item.diff_history.iter().rev().take(2) {
                history.push(
                    json!({"path": item.file_name, "diff": take_text(diff, &mut history_budget)}),
                );
            }
        }
        let mut context_budget = 8_000;
        let mut additional = Vec::new();
        for item in request.additional_files.iter().take(8) {
            for (index, content) in item.visible_range_content.iter().enumerate().take(3) {
                additional.push(json!({"path": item.relative_workspace_path, "start_line": item.start_line_number_one_indexed.get(index), "text": take_text(content, &mut context_budget)}));
            }
        }
        for item in request.context_items.iter().take(8) {
            additional.push(json!({"path": item.relative_workspace_path, "text": take_text(&item.contents, &mut context_budget)}));
        }
        let mut diagnostic_budget = 2_000;
        let diagnostics: Vec<_> = request.linter_errors.iter().flat_map(|errors| errors.errors.iter()).take(8)
            .map(|error| json!({"message": take_text(&error.message, &mut diagnostic_budget), "range": error.range})).collect();
        let input = serde_json::to_string(&json!({
            "operation": if prediction { "predict" } else { "edit" },
            "path": file.relative_workspace_path,
            "language": file.language_id,
            "cursor": {"line": cursor_line, "column_utf16": column},
            "lines": numbered, "recent_edits_newest_first": history,
            "other_files": additional, "diagnostics": diagnostics,
        }))?;
        let line_ending = match file.line_ending.as_deref() {
            Some("\r\n") => "\r\n",
            Some("\n") => "\n",
            _ if snapshot.contents.contains("\r\n") => "\r\n",
            _ => "\n",
        }
        .into();
        Ok(Self {
            input,
            lines,
            start_line,
            cursor_line,
            line_ending,
        })
    }

    pub fn edit(&self, output: &str) -> Result<Option<Edit>> {
        let value = decode_object(output)?;
        if value.get("next_cursor_line").is_some() {
            return Ok(None); // Validated by jump() before any frames are sent.
        }
        if value.as_object().is_some_and(|object| object.is_empty()) {
            return Ok(None);
        }
        let proposed: ProposedEdit = serde_json::from_value(value)?;
        let end = self.start_line + self.lines.len() as i32 - 1;
        if proposed.start_line < self.start_line
            || proposed.end_line > end
            || proposed.end_line < proposed.start_line
        {
            return Err(Error::Provider(
                "TAB model proposed an out-of-bounds edit".into(),
            ));
        }
        if proposed.text.len() > 32_000 || proposed.text.contains('\0') {
            return Err(Error::Provider(
                "TAB model returned invalid replacement text".into(),
            ));
        }
        let first = (proposed.start_line - self.start_line) as usize;
        let last = (proposed.end_line - self.start_line) as usize;
        let normalized = proposed.text.replace("\r\n", "\n");
        if normalized == self.lines[first..=last].join("\n") {
            return Ok(None);
        }
        Ok(Some(Edit {
            start_line: proposed.start_line,
            end_line: proposed.end_line,
            text: if self.line_ending == "\r\n" {
                normalized.replace('\n', "\r\n")
            } else {
                normalized
            },
        }))
    }

    pub fn prediction(&self, output: &str) -> Result<Option<i32>> {
        let value = decode_object(output)?;
        if value.as_object().is_some_and(|object| object.is_empty()) {
            return Ok(None);
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Prediction {
            line: i32,
        }
        let prediction: Prediction = serde_json::from_value(value)?;
        if prediction.line < self.start_line
            || prediction.line >= self.start_line + self.lines.len() as i32
        {
            return Err(Error::Provider(
                "TAB model predicted an out-of-bounds cursor location".into(),
            ));
        }
        Ok((prediction.line != self.cursor_line).then_some(prediction.line))
    }

    pub fn jump(&self, output: &str, path: &str) -> Result<Option<wire::CursorPredictionTarget>> {
        let value = decode_object(output)?;
        if value.get("next_cursor_line").is_none() {
            return Ok(None);
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Jump {
            next_cursor_line: i32,
        }
        let jump: Jump = serde_json::from_value(value)?;
        let index = jump
            .next_cursor_line
            .checked_sub(self.start_line)
            .and_then(|offset| usize::try_from(offset).ok())
            .filter(|index| *index < self.lines.len())
            .ok_or_else(|| {
                Error::Provider("TAB model predicted an out-of-bounds cursor location".into())
            })?;
        Ok(
            (jump.next_cursor_line != self.cursor_line).then(|| wire::CursorPredictionTarget {
                relative_path: path.into(),
                line_number_one_indexed: jump.next_cursor_line,
                expected_content: self.lines[index].clone(),
                should_retrigger_cpp: true,
            }),
        )
    }
}

fn take_text(text: &str, budget: &mut usize) -> String {
    let mut end = text.len().min(*budget);
    while !text.is_char_boundary(end) {
        end -= 1
    }
    *budget -= end;
    text[..end].to_owned()
}

fn decode_object(text: &str) -> Result<Value> {
    let text = text.trim();
    // Common chat models wrap structured answers in a single Markdown fence.
    let text = if text.starts_with("```") && text.ends_with("```") {
        text.split_once('\n')
            .map(|(_, body)| body[..body.len() - 3].trim())
            .unwrap_or(text)
    } else {
        text
    };
    let value: Value = serde_json::from_str(text)?;
    if !value.is_object() {
        return Err(Error::Provider(
            "TAB model must return a JSON object".into(),
        ));
    }
    Ok(value)
}
