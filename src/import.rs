//! This can handle any of the formats, including a combination of them.

use crate::{CardBySetNumber, CardFinish, Decklist, DecklistEntry};
use std::str::Lines;
use thiserror::Error;

#[derive(Debug, Clone, Error)]
pub enum LoadDecklistError {
    #[error("Failed to parse line: {0}")]
    FailedToParseLine(String),
    #[error("Extra section: {0}")]
    ExtraSection(String),
}

fn parse_decklist_entry(line: &str) -> Option<DecklistEntry> {
    // Original Regex (named capture groups are not supported in JS):
    // r"^(?P<amount>\d+) (?P<name>.+?)(?: \((?P<set>[^)]+)\) (?P<collector_number>[^ ]+)(?: (?P<finish>.+))?)?$"

    // Note: Our consumer currently assumes that all Optional parameters
    //       are leaves at the end.
    const REGEX: &'static str = r"^(\d+) (.+?)(?: \(([^)]+)\) ([^ ]+)(?: (.+))?)?$";

    const CGROUP_AMOUNT: usize = 1;
    const CGROUP_NAME: usize = 2;
    const CGROUP_SET: usize = 3;
    const CGROUP_COLLECTOR_NUMBER: usize = 4;
    const CGROUP_FINISH: usize = 5;

    let c = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use std::sync::OnceLock;
            static RE: OnceLock<regex::Regex> = OnceLock::new();
            RE.get_or_init(|| regex::Regex::new(REGEX).unwrap())
                .captures(line)?
        }

        #[cfg(target_arch = "wasm32")]
        {
            web_sys::js_sys::RegExp::new(REGEX, "")
                .exec(line)?
                .into_iter()
                .filter_map(|e| e.as_string())
                .collect_vec()
        }
    };

    let finish = c.get(CGROUP_SET).and_then(|_| {
        // on moxfield, non-existing finish means nonfoil
        c.get(CGROUP_FINISH)
            .and_then(|s| moxfield_finish(s.as_str()))
            .or(Some(CardFinish::Nonfoil))
    });

    Some(DecklistEntry {
        amount: c.get(CGROUP_AMOUNT)?.as_str().parse().ok()?,
        name: c.get(CGROUP_NAME)?.as_str().to_string(),
        moxfield_data: c.get(CGROUP_SET).map(|s| {
            (
                CardBySetNumber {
                    set_id: s.as_str().to_string(),
                    set_number: c
                        .get(CGROUP_COLLECTOR_NUMBER)
                        .map(|s| s.as_str().to_string())
                        .unwrap_or_default(),
                },
                finish,
            )
        }),
    })
}

pub fn parse_decklist(text: &str) -> (Decklist, Vec<LoadDecklistError>) {
    let mut errors = vec![];
    let mut lines_iter = text.lines();
    let mut result = Decklist {
        name: None,
        maindeck: vec![],
        sideboard: vec![],
        commanders: vec![],
    };

    let mut card_section_index = 0;

    while let Some(line) = lines_iter.next() {
        match line {
            "About" => parse_arena_about(&mut lines_iter, &mut result),
            "Commander" => {
                result.commanders = parse_entry_list(&mut lines_iter, &mut errors);
            }
            "Deck" => {
                result.maindeck = parse_entry_list(&mut lines_iter, &mut errors);
            }
            "Sideboard" => {
                result.sideboard = parse_entry_list(&mut lines_iter, &mut errors);
            }
            "SIDEBOARD:" => {
                result.sideboard = parse_entry_list(&mut lines_iter, &mut errors);
            }
            entry => {
                let sublist = match card_section_index {
                    0 => &mut result.maindeck,
                    1 => &mut result.commanders,
                    _ => {
                        errors.push(LoadDecklistError::ExtraSection(entry.to_string()));
                        break;
                    }
                };

                if let Some(first_card) = parse_decklist_entry(entry) {
                    sublist.push(first_card);
                } else {
                    errors.push(LoadDecklistError::FailedToParseLine(entry.to_string()));
                }
                sublist.extend(parse_entry_list(&mut lines_iter, &mut errors));

                card_section_index += 1;
            }
        }
    }

    (result, errors)
}

fn parse_entry_list(lines: &mut Lines, errors: &mut Vec<LoadDecklistError>) -> Vec<DecklistEntry> {
    let mut result = vec![];

    while let Some(line) = lines.next() {
        if line.is_empty() {
            break;
        }

        if let Some(entry) = parse_decklist_entry(line) {
            result.push(entry);
        } else {
            errors.push(LoadDecklistError::FailedToParseLine(line.to_string()));
        }
    }

    result
}

fn parse_arena_about(lines: &mut Lines, result: &mut Decklist) {
    while let Some(line) = lines.next() {
        if line.is_empty() {
            break;
        }
        if let Some(name) = line.strip_prefix("Name ") {
            result.name = Some(name.to_string());
        }
        // Else we ignore it.
    }
}

fn moxfield_finish(finish: &str) -> Option<CardFinish> {
    match finish {
        "*F*" => Some(CardFinish::Foil),
        "*E*" => Some(CardFinish::EtchedFoil),
        // TODO: Output a warning, not an error, on unknown finishes
        _ => None,
    }
}

impl DecklistEntry {
    pub fn new(amount: u32, name: &str) -> Self {
        Self {
            amount,
            name: name.to_string(),
            moxfield_data: None,
        }
    }

    pub fn new_moxfield(
        amount: u32,
        name: &str,
        set: &str,
        collector_number: &str,
        finish: CardFinish,
    ) -> Self {
        Self {
            amount,
            name: name.to_string(),
            moxfield_data: Some((
                CardBySetNumber {
                    set_id: set.to_string(),
                    set_number: collector_number.to_string(),
                },
                Some(finish),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dedent::dedent;

    #[test]
    fn test_parse_decklist_entry() {
        assert_eq!(
            parse_decklist_entry("1 Arahbo, Roar of the World (C17) 35 *F*"),
            Some(DecklistEntry {
                amount: 1,
                name: "Arahbo, Roar of the World".to_string(),
                moxfield_data: Some((
                    CardBySetNumber {
                        set_id: "C17".to_string(),
                        set_number: "35".to_string(),
                    },
                    Some(CardFinish::Foil)
                )),
            })
        );
    }

    #[test]
    fn test_parse_decklist() {
        // Mtg Arena format
        assert_eq!(
            parse_decklist(dedent!(
                r#"
                   About
                   Name Big Cats (v3)

                   Commander
                   1 Arahbo, Roar of the World

                   Deck
                   1 Adorned Pouncer
                   1 Arcane Signet

                   Sideboard
                   1 Kaheera, the Orphanguard
                   "#
            ))
            .0,
            Decklist {
                name: Some("Big Cats (v3)".to_string()),
                maindeck: vec![
                    DecklistEntry::new(1, "Adorned Pouncer"),
                    DecklistEntry::new(1, "Arcane Signet"),
                ],
                sideboard: vec![DecklistEntry::new(1, "Kaheera, the Orphanguard")],
                commanders: vec![DecklistEntry::new(1, "Arahbo, Roar of the World")],
            }
        );

        // Magic Online format
        assert_eq!(
            parse_decklist(dedent!(
                r#"
                   1 Adorned Pouncer
                   1 Ajani's Chosen
                   1 Arcane Signet

                   SIDEBOARD:
                   1 Kaheera, the Orphanguard

                   1 Arahbo, Roar of the World
                   "#
            ))
            .0,
            Decklist {
                name: None,
                maindeck: vec![
                    DecklistEntry::new(1, "Adorned Pouncer"),
                    DecklistEntry::new(1, "Ajani's Chosen"),
                    DecklistEntry::new(1, "Arcane Signet"),
                ],
                sideboard: vec![DecklistEntry::new(1, "Kaheera, the Orphanguard")],
                commanders: vec![DecklistEntry::new(1, "Arahbo, Roar of the World")],
            }
        );

        // Moxfield format
        assert_eq!(
            parse_decklist(dedent!(
                r#"
                   1 Yavimaya, Cradle of Growth (MH2) 261
                   1 Zendikar Resurgent (C17) 160 *F*

                   SIDEBOARD:
                   1 Kaheera, the Orphanguard (PIKO) 224p"#
            ))
            .0,
            Decklist {
                name: None,
                maindeck: vec![
                    DecklistEntry::new_moxfield(
                        1,
                        "Yavimaya, Cradle of Growth",
                        "MH2",
                        "261",
                        CardFinish::Nonfoil
                    ),
                    DecklistEntry::new_moxfield(
                        1,
                        "Zendikar Resurgent",
                        "C17",
                        "160",
                        CardFinish::Foil
                    ),
                ],
                sideboard: vec![DecklistEntry::new_moxfield(
                    1,
                    "Kaheera, the Orphanguard",
                    "PIKO",
                    "224p",
                    CardFinish::Nonfoil
                ),],
                commanders: vec![],
            }
        );
    }
}
