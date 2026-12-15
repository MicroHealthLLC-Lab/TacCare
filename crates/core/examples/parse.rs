//! Reads lines of spoken text and shows what would go on the card.
fn main() {
    for l in std::io::stdin().lines().map_while(Result::ok) {
        let h = taccare_core::voice::parse(&l);
        println!("{l}");
        h.items.iter().for_each(|i| println!("    {i:?}"));
        println!("    notes {:?}", h.notes);
    }
}
