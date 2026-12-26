pub mod api;
pub mod jalali;
pub mod model;
pub mod notify;
pub mod reminder;
pub mod store;
pub mod sync;

#[cfg(target_os = "android")]
mod android;
