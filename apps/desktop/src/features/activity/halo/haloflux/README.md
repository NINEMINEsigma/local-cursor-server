# HALOFLUX renderer

Adapted from **HALOFLUX by Ryder191 (RYDER CODE / Ms MAIKEBAIs CAT)**.
Source: https://github.com/Ryder191/haloflux
Upstream commit: `016bef651c4f911f08039ba159d36a6f246ff5d2`, `lab.html` main-stage script.

This directory is covered by [LICENSE.txt](LICENSE.txt), including its required notices and noncommercial restriction, separately from the host application's MIT-licensed code. The license is bundled as an asset and linked from the activity dashboard.

Modifications:
- Encapsulated the renderer in an instance owned by React, without global listeners or animation loops.
- Fixed logical geometry at 1856 × 544; the host uniformly scales and crops it without rebuilding the simulation.
- Replaced wall-clock timers with a simulation-time queue so pause, backgrounding and disposal stop all animation work.
- Bound ring speed and beam brightness to real activity with smooth transitions.
- Omitted demo panels, console, audio, callouts, remote fonts and local-storage settings.

The ring's tiny charts and text are original decorative graphics, **not telemetry**. Real statistics are rendered by the host dashboard outside the canvas. Upstream pixel sizes inside this renderer describe artwork, not application typography.
