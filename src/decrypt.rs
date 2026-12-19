use crate::read;

pub fn run() {
    let total = read::sector_count();
    let header = read::read_sector(0);
}
