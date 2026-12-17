//! Datenpipeline: Byte-Schicht, Shard-Format, Manifest, Loader, Generatoren.
//!
//! Reihenfolge im Projekt (Roadmap Abschnitt "Vom Nullpunkt zum ersten Modell"):
//! Daten erzeugen -> als Bytes aufbereiten -> Modell definieren -> Training.
//!
//! Zwei Generatoren, bewusst getrennt:
//!
//! - [`generate`] - kleiner Beispieldatensatz fuer Tests und die Smoke-Kette
//!   (`shiro gen-sample`). Ein Syllogismus und eine Addition, je Datensatz rund
//!   100 Bytes.
//! - [`logic`] - der Korpus "Logik und analytisches Denken" mit fuenf
//!   Aufgabentypen, drei Schwierigkeitsgraden und getrennten Trainings- und
//!   Held-out-Vorraten (`shiro data generate-logic`). Siehe `LOGIC_ANALYTICS.md`.

pub mod algebra;
pub mod backup;
pub mod curriculum;
pub mod bytes;
pub mod format;
pub mod formatgen;
pub mod formats;
pub mod einheit;
pub mod folge;
pub mod formel;
pub mod games;
pub mod generate;
pub mod geometrie;
pub mod geschlossen;
pub mod gleichung;
pub mod kontext;
pub mod loader;
pub mod logic;
pub mod manifest;
pub mod mathverify;
pub mod mix;
pub mod orthographie;
pub mod paraphrase;
pub mod potenzen;
pub mod preflight;
pub mod prozent;
pub mod quant;
pub mod rechnen;
pub mod satzmuster;
pub mod semantics;
pub mod regel;
pub mod seeds;
pub mod seq;
pub mod si;
pub mod seqgen;
pub mod sprachlogik;
pub mod sprachmix;
pub mod textimport;
pub mod vielfalt;
pub mod uebersetzung;
pub mod vielfaltmessung;
pub mod bruch;
pub mod detektiv;
pub mod zahl;
