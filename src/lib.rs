mod import;

pub use import::*;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardBySetNumber {
    pub set_id: String,
    pub set_number: String,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum CardFinish {
    Nonfoil,
    Foil,
    EtchedFoil,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DecklistEntry {
    amount: u32,
    name: String,
    moxfield_data: Option<(CardBySetNumber, Option<CardFinish>)>,
}

#[derive(Debug, PartialEq)]
pub struct Decklist {
    name: Option<String>,
    maindeck: Vec<DecklistEntry>,
    sideboard: Vec<DecklistEntry>,
    commanders: Vec<DecklistEntry>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {}
}
