//! Chat Dock: logika tampilan chat, port dari `src/ui/app.js` (bagian dock; struktur p5/rv/cozy hanya untuk overlay OBS = tahap 4).
//! Tahap 3a-1: pesan chat biasa (`add` -> `buildStd` + `styleMsg` + `mbdPut`). Berikutnya: kartu aktivitas (`addAct`), `applyStyle`, bilah penonton/status.
pub mod defaults;
pub mod chat;
pub mod activity;
pub mod notifications;
pub mod hearts;
