//! `#[derive(AppService)]` in a crate on `tinto_app` alone names `::tinto_app::di::AppService`.

use tinto_app::AppService;

#[derive(AppService)]
pub struct Greeting(pub &'static str);

fn is_app_service<T: ::tinto_app::di::AppService>() {}

pub fn check() {
    is_app_service::<Greeting>();
}
