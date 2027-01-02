//! Rival expansion, raids and sieges. Skipped while replaying version 1 saves.
use super::*;

pub const EXPANDS_FROM: u64 = 160;
pub const RAIDS_FROM: u64 = 400;
pub const RAID_EVERY: u64 = 200;
const RAID_LENGTH: u64 = 60;
/// Ticks an undefended colony must be held before it falls.
pub const SIEGE_TICKS: u64 = 10;
const MAX_SECTORS: usize = 8;
/// Credits kept back so that colonies never starve fighter production.
const CASH_RESERVE: u64 = 120;

fn distance(a: usize, b: usize) -> usize {
    (a % 5).abs_diff(b % 5) + (a / 5).abs_diff(b / 5)
}

impl Galaxy {
    /// Runs every 20 ticks, after fighters are built and given their default targets.
    pub fn rival_strategy(&mut self) {
        let Some(home) = self.sectors.iter().position(|s| s.owner == Some(1)) else { return };
        let home = self.sectors.iter().position(|s| s.owner == Some(1) && s.plants.contains(&Plant::Yard)).unwrap_or(home);
        self.rival_mining(home);
        if self.tick >= EXPANDS_FROM && self.tick.is_multiple_of(80) { self.rival_expand(home); }
        if self.tick >= RAIDS_FROM && self.tick % RAID_EVERY < RAID_LENGTH { self.rival_raid(); }
    }

    fn rival_mining(&mut self, home: usize) {
        let Some(target) = (0..N).filter(|&i| i != home && self.sectors[i].ore > 0 && self.sectors[i].owner != Some(0)).min_by_key(|&i| (distance(i, home), i)) else { return };
        for s in &mut self.ships {
            if s.owner != 1 || s.hull == 0 || s.class != Class::Freighter || s.cargo.is_some() { continue }
            if match s.order { Order::Idle => true, Order::Mine(from, _) => self.sectors[from].ore == 0, _ => false } {
                s.order = Order::Mine(target, home);
                s.delivering = false;
            }
        }
        let (_, _, _, cost, parts) = Class::Freighter.stats();
        let yard = &mut self.sectors[home];
        if !self.ships.iter().any(|s| s.owner == 1 && s.hull > 0 && s.class == Class::Freighter) && yard.plants.contains(&Plant::Yard) && self.credits[1] >= cost && yard.stock[2] >= parts {
            self.credits[1] -= cost;
            yard.stock[2] -= parts;
            self.ships.push(ship(1, home, Order::Mine(target, home)));
            self.programs.push(None);
            self.scripts.push(None);
        }
    }

    fn rival_expand(&mut self, home: usize) {
        let owned: Vec<usize> = (0..N).filter(|&i| self.sectors[i].owner == Some(1)).collect();
        if owned.len() >= MAX_SECTORS || self.credits[1] < 80 + CASH_RESERVE { return }
        let site = (0..N).filter(|&i| self.sectors[i].owner.is_none() && owned.iter().any(|&o| distance(o, i) == 1)).min_by_key(|&i| (self.sectors[i].ore == 0, distance(i, home), i));
        if let Some(p) = site {
            self.credits[1] -= 80;
            self.sectors[p].owner = Some(1);
            self.sectors[p].plants.push(Plant::Solar);
        }
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn next_raid(&self) -> u64 {
        (self.tick / RAID_EVERY + 1).saturating_mul(RAID_EVERY).max(RAIDS_FROM)
    }

    /// Each wave sends two or more fighters to the weakest nearby colony. They hold it until the wave
    /// ends, unless an armed ship comes close enough to fight.
    fn rival_raid(&mut self) {
        let raiders: Vec<usize> = (0..self.ships.len()).filter(|&i| self.ships[i].owner == 1 && self.ships[i].hull > 0 && self.ships[i].class.stats().2 > 0).collect();
        let launching = self.tick.is_multiple_of(RAID_EVERY);
        if launching && raiders.len() < 2 { return }
        let Some(&first) = raiders.first() else { return };
        let lead = self.ships[first].pos;
        let Some(target) = (0..N).filter(|&i| self.owned(i)).min_by_key(|&i| (self.sectors[i].defense / 50 + distance(lead, i) as u64, i)) else { return };
        for id in raiders {
            let (pos, shield) = (self.ships[id].pos, self.ships[id].shield);
            if self.ships.iter().any(|e| e.owner == 0 && e.hull > 0 && e.class.stats().2 > 0 && distance(e.pos, pos) <= 2) { continue }
            if launching { self.ships[id].order = Order::Move(target); }
            else if self.owned(pos) && shield > 0 { self.ships[id].order = Order::Idle; }
        }
    }

    /// Raiders break off once colony defenses have burned through their shields.
    fn rival_retreat(&mut self) {
        let Some(home) = self.sectors.iter().position(|s| s.owner == Some(1)) else { return };
        for s in &mut self.ships {
            let sector = &self.sectors[s.pos];
            if s.owner == 1 && s.hull > 0 && s.shield == 0 && matches!(s.order, Order::Idle) && sector.owner == Some(0) && sector.defense > 0 { s.order = Order::Move(home); }
        }
    }

    pub fn sieges(&mut self) {
        self.rival_retreat();
        for p in 0..N {
            let present = |owner: usize, armed: bool| self.ships.iter().any(|s| s.owner == owner && s.hull > 0 && s.pos == p && (!armed || s.class.stats().2 > 0));
            let pressed = self.tick >= RAIDS_FROM && self.owned(p) && self.sectors[p].defense == 0 && present(1, true) && !present(0, false);
            self.sectors[p].siege = if pressed { self.sectors[p].siege + 1 } else { 0 };
            if self.sectors[p].siege >= SIEGE_TICKS { self.lose_sector(p); }
        }
    }

    /// Hands a colony to the rival and cancels every player order, program and script that needs it.
    /// Ships on a cancelled route drop their cargo: they could not be given new orders while loaded.
    fn lose_sector(&mut self, p: usize) {
        let s = &mut self.sectors[p];
        s.owner = Some(1);
        s.siege = 0;
        s.reserve = None;
        s.policies = [None; 4];
        for (i, s) in self.ships.iter_mut().enumerate() {
            if s.owner != 0 || s.hull == 0 { continue }
            let program_lost = match self.programs[i] {
                Some(Program::Mine(h) | Program::Supply(_, h, _)) => h == p,
                Some(Program::Script(_)) => self.scripts[i].as_ref().is_some_and(|vm| vm.code.iter().any(|op| matches!(*op, Instruction::Mine(h) | Instruction::Supply(_, h, _) | Instruction::IfStock(_, h, _, _) if h == p))),
                _ => false,
            };
            if program_lost { self.programs[i] = None; self.scripts[i] = None; }
            if program_lost || matches!(s.order, Order::Mine(_, h) if h == p) || matches!(s.order, Order::Haul(_, a, b) if a == p || b == p) {
                s.order = Order::Idle;
                s.cargo = None;
                s.delivering = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raid(defense: u64) -> Galaxy {
        let mut g = Galaxy::new();
        g.tick = RAIDS_FROM;
        g.credits[0] = 500;
        g.build(12).unwrap();
        g.sectors[12].defense = defense;
        let mut f = ship(1, 12, Order::Idle);
        f.class = Class::Fighter;
        g.ships.push(f);
        g.programs.push(None);
        g.scripts.push(None);
        g
    }

    #[test]
    fn colony_falls_only_after_full_siege() {
        let mut g = raid(0);
        command(&mut g, &["policy", "12", "ore", "1", "2"]).unwrap();
        for _ in 1..SIEGE_TICKS { g.sieges(); }
        assert!(g.owned(12));
        g.ships[0].pos = 12;
        g.sieges();
        assert_eq!(g.sectors[12].siege, 0);
        g.ships[0].pos = 0;
        for _ in 0..SIEGE_TICKS { g.sieges(); }
        assert_eq!(g.sectors[12].owner, Some(1));
        assert!(g.sectors[12].policies[0].is_none());
    }

    #[test]
    fn defenses_and_early_game_block_sieges() {
        let mut g = raid(50);
        for _ in 0..50 { g.sieges(); }
        assert!(g.owned(12));
        let mut g = raid(0);
        g.tick = RAIDS_FROM - 1;
        for _ in 0..50 { g.sieges(); }
        assert!(g.owned(12));
    }

    #[test]
    fn losing_a_colony_frees_its_ships() {
        let mut g = raid(0);
        g.script(0, "mine 12;wait").unwrap();
        g.ships[0].order = Order::Mine(3, 12);
        g.ships[0].cargo = Some((Good::Ore, 5));
        g.lose_sector(12);
        assert!(g.programs[0].is_none() && g.scripts[0].is_none());
        g.order(0, Order::Move(4)).unwrap();
    }

    #[test]
    fn raids_come_in_waves_and_break_on_defenses() {
        let outcome = |defense: u64| {
            let mut g = Galaxy::new();
            g.sectors[0].defense = defense;
            for _ in 1..RAIDS_FROM { g.step(); }
            assert!(g.owned(0));
            assert_eq!(g.next_raid(), RAIDS_FROM);
            for _ in 0..RAID_LENGTH { g.step(); }
            g
        };
        assert!(!outcome(0).owned(0));
        let g = outcome(300);
        assert!(g.owned(0) && g.sectors[0].defense > 0 && g.sectors[0].defense < 300);
        assert!(g.ships.iter().filter(|s| s.class == Class::Fighter).all(|s| s.pos != 0));
    }

    #[test]
    fn rival_expands_and_replaces_its_miner() {
        let mut g = Galaxy::new();
        g.credits[1] = 1000;
        g.ships[1].hull = 0;
        g.tick = EXPANDS_FROM;
        g.rival_strategy();
        assert_eq!(g.sectors.iter().filter(|s| s.owner == Some(1)).count(), 2);
        assert!(g.ships.iter().any(|s| s.owner == 1 && s.hull > 0 && matches!(s.order, Order::Mine(_, 24))));
    }

    #[test]
    fn old_saves_replay_without_expansion() {
        let mut g = Galaxy::new();
        g.legacy = true;
        for _ in 0..1000 { g.step(); }
        assert_eq!(g.sectors.iter().filter(|s| s.owner == Some(1)).count(), 1);
        assert!(g.owned(0));
    }

    #[test]
    #[ignore = "balance report: cargo test balance -- --ignored --nocapture"]
    fn balance() {
        for plan in [&[][..], &["auto 0 0"], &["auto 0 0", "reserve 0 30", "wall"], &["auto 0 0", "reserve 0 40", "buy 0 fighter"]] {
            let mut g = Galaxy::new();
            let mut line = String::new();
            for c in plan { let _ = command(&mut g, &c.split(' ').collect::<Vec<_>>()); }
            let (mut spent, mut lowest) = (0, u64::MAX);
            for t in 1..=1500u64 {
                g.step();
                if plan.len() > 2 && t % 20 == 0 && g.owned(0) {
                    let wall = plan[2] == "wall";
                    let fighters = g.ships.iter().filter(|s| s.owner == 0 && s.hull > 0 && s.class == Class::Fighter).count();
                    if if wall { g.sectors[0].defense < 250 } else { fighters < 3 } && command(&mut g, &(if wall { "fortify 0" } else { "buy 0 fighter" }).split(' ').collect::<Vec<_>>()).is_ok() { spent += 1; }
                }
                if t >= RAIDS_FROM { lowest = lowest.min(g.sectors[0].defense); }
                if [200, 400, 450, 600, 1000, 1500].contains(&t) {
                    let n = |o| g.sectors.iter().filter(|s| s.owner == Some(o)).count();
                    let f = |o| g.ships.iter().filter(|s| s.owner == o && s.hull > 0 && s.class == Class::Fighter).count();
                    line += &format!("\n  t{t}: sectors {}/{} fighters {}/{} credits {}/{} home defense {} parts {}/{}", n(0), n(1), f(0), f(1), g.credits[0], g.credits[1], g.sectors[0].defense, g.sectors[0].stock[2], g.sectors[24].stock[2]);
                }
            }
            println!("{plan:?} defensive buys {spent}, lowest defense {lowest}{line}");
        }
    }
}
