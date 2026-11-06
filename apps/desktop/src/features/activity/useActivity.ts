import { useEffect, useState } from "react";
import { useKeepAliveContext } from "keepalive-for-react";
import { api, type ActivitySnapshot } from "../../shared/api";

/** Poll only while visible; each request finishes before scheduling its successor. */
export function useActivity() {
  const { active } = useKeepAliveContext();
  const [visible, setVisible] = useState(!document.hidden);
  const [snapshot, setSnapshot] = useState<ActivitySnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [version, setVersion] = useState(0);

  useEffect(() => {
    const change = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", change);
    change();
    return () => document.removeEventListener("visibilitychange", change);
  }, []);

  useEffect(() => {
    if (!active || !visible) return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    let request: AbortController;
    const poll = async () => {
      request = new AbortController();
      const timeout = setTimeout(() => request.abort(), 10_000);
      setLoading(true);
      try {
        const next = await api.activity(request.signal);
        if (!disposed) {
          setSnapshot(next);
          setError(null);
        }
      } catch (cause) {
        if (!disposed) setError(cause instanceof Error ? cause.message : String(cause));
      } finally {
        clearTimeout(timeout);
        if (!disposed) {
          setLoading(false);
          timer = setTimeout(poll, 2_000);
        }
      }
    };
    void poll();
    return () => {
      disposed = true;
      clearTimeout(timer);
      request?.abort();
    };
  }, [active, visible, version]);

  return { snapshot, error, loading, active: active && visible, refresh: () => setVersion(value => value + 1) };
}
