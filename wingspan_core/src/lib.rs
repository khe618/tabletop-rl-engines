//! Wingspan (base game), 2 to 5 players: the rules, and simple scripted bots.

pub mod answer;
pub mod bots;
pub mod data;
pub mod facts;
pub mod json;
pub mod power;
pub mod redeal;
pub mod rng;
pub mod score;
pub mod sim;
pub mod state;
pub mod turn;
#[cfg(test)]
mod hidden_tests;
#[cfg(test)]
mod tests;
