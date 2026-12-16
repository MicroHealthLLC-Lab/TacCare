//! TacCare core. Everything here is pure and runs the same on the phone, in the
//! web view (WebAssembly) and in tests.
pub mod advice;
pub mod ai;
pub mod api;
pub mod ask;
pub mod body;
pub mod card;
pub mod content;
pub mod fhir;
pub mod figure;
pub mod find;
pub mod finding;
pub mod handoff;
pub mod ident;
pub mod model;
pub mod pdf;
pub mod photo;
pub mod roster;
pub mod spoken;
pub mod timers;
pub mod units;
pub mod voice;
pub mod walk;

pub use card::Card;
pub use model::*;
