use super::DiReady;

/// Marker for DI services (Tinto's `TintoService`). Implement it with
/// `#[derive(AppService)]`, or for a trait object with
/// `impl tinto_app::di::AppService for dyn MyTrait {}`.
pub trait AppService: DiReady {}
