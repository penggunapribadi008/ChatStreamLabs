//! Chat Dock: logika tampilan chat, port dari `src/ui/app.js` (bagian dock; struktur p5/rv/cozy hanya untuk overlay OBS = tahap 4).
//! Mencakup pesan, aktivitas, notifikasi, gaya Dock, bilah penonton dan antrean frame.
pub mod defaults;
pub mod chat;
pub mod activity;
pub mod notifications;
pub mod hearts;
pub mod dock_style;
pub mod header;
pub mod message_list;
