//! Versioned text snapshots of a whole galaxy.
//!
//! Saves hold state, not commands, so changing the simulation rules never changes an existing save.
//! Every index is checked on load: a damaged save is an error, never a panic.
use super::*;

const HEADER: &str = "forgegalaxy-save 2";
const MAX: u64 = 1_000_000_000_000;
const GOODS: [&str; 4] = ["ore", "metal", "parts", "energy"];
const PLANTS: [(Plant, &str); 5] = [(Plant::Solar, "solar"), (Plant::Refinery, "refinery"), (Plant::Assembler, "assembler"), (Plant::Market, "market"), (Plant::Yard, "yard")];
const CLASSES: [(Class, &str); 4] = [(Class::Freighter, "freighter"), (Class::Fighter, "fighter"), (Class::Frigate, "frigate"), (Class::Destroyer, "destroyer")];
const FORMATIONS: [(Formation, &str); 3] = [(Formation::Line, "line"), (Formation::Screen, "screen"), (Formation::Wedge, "wedge")];

fn name<T: PartialEq + Copy>(table: &[(T, &'static str)], value: T) -> &'static str {
    table.iter().find(|(v, _)| *v == value).map_or("?", |(_, n)| n)
}
fn lookup<T: Copy>(table: &[(T, &str)], text: &str) -> Result<T, String> {
    table.iter().find(|(_, n)| *n == text).map(|(v, _)| *v).ok_or(format!("unknown name {text}"))
}
fn number(text: &str) -> Result<u64, String> {
    text.parse::<u64>().ok().filter(|n| *n <= MAX).ok_or(format!("bad number {text}"))
}
fn index(text: &str, len: usize) -> Result<usize, String> {
    number(text).ok().map(|n| n as usize).filter(|n| *n < len).ok_or(format!("bad index {text}"))
}
fn good(text: &str) -> Result<Good, String> {
    Good::parse(text).ok_or(format!("unknown good {text}"))
}
fn optional<T>(text: &str, parse: impl Fn(&str) -> Result<T, String>) -> Result<Option<T>, String> {
    if text == "-" { Ok(None) } else { parse(text).map(Some) }
}
fn join(values: &[u64]) -> String {
    values.iter().map(u64::to_string).collect::<Vec<_>>().join(" ")
}

fn instruction(op: &Instruction) -> String {
    match *op {
        Instruction::Mine(h) => format!("mine {h}"),
        Instruction::Supply(g, h, n) => format!("supply {} {h} {n}", GOODS[g as usize]),
        Instruction::IfStock(g, h, n, j) => format!("ifstock {} {h} {n} {j}", GOODS[g as usize]),
        Instruction::Engage => "engage".into(),
        Instruction::Move(p) => format!("move {p}"),
        Instruction::Jump(j) => format!("jump {j}"),
        Instruction::Wait => "wait".into(),
    }
}

pub fn write(g: &Galaxy) -> String {
    let mut out = vec![HEADER.to_string()];
    out.push(format!("galaxy {} {} {} {} {}", g.tick, join(&g.credits), g.market_price, join(&g.commodity_prices), join(&g.delivered)));
    for s in &g.sectors {
        let policies = s.policies.iter().map(|p| p.map_or("-".into(), |(lo, hi)| format!("{lo}:{hi}"))).collect::<Vec<_>>().join(" ");
        let plants = s.plants.iter().map(|p| format!(" {}", name(&PLANTS, *p))).collect::<String>();
        out.push(format!("sector {} {} {} {} {} {policies}{plants}", s.owner.map_or("-".into(), |o| o.to_string()), s.ore, s.defense, s.reserve.map_or("-".into(), |r| r.to_string()), join(&s.stock)));
    }
    for (id, s) in g.sectors.iter().enumerate().filter(|(_, s)| s.siege > 0) {
        out.push(format!("siege {id} {}", s.siege));
    }
    for (id, s) in g.ships.iter().enumerate() {
        let cargo = s.cargo.map_or("-".into(), |(c, n)| format!("{}:{n}", GOODS[c as usize]));
        let order = match s.order {
            Order::Idle => "idle".into(),
            Order::Mine(a, b) => format!("mine:{a}:{b}"),
            Order::Haul(c, a, b) => format!("haul:{}:{a}:{b}", GOODS[c as usize]),
            Order::Attack(t) => format!("attack:{t}"),
            Order::Move(p) => format!("move:{p}"),
        };
        let program = match g.programs[id] {
            None => "-".into(),
            Some(Program::Merchant) => "merchant".into(),
            Some(Program::Network) => "network".into(),
            Some(Program::Engage) => "engage".into(),
            Some(Program::Script(_)) => "script".into(),
            Some(Program::Mine(h)) => format!("mine:{h}"),
            Some(Program::Move(p)) => format!("move:{p}"),
            Some(Program::Supply(c, h, n)) => format!("supply:{}:{h}:{n}", GOODS[c as usize]),
        };
        out.push(format!("ship {} {} {} {} {} {} {} {cargo} {} {order} {program}", s.owner, s.pos, name(&CLASSES, s.class), s.hull, s.shield, s.armor, s.weapon, s.delivering as u8));
    }
    for (id, script) in g.scripts.iter().enumerate() {
        if let Some(vm) = script {
            out.push(format!("script {id} {} {}", vm.pc, vm.code.iter().map(instruction).collect::<Vec<_>>().join(";")));
        }
    }
    for (members, formation) in g.fleets.iter().zip(&g.formations) {
        out.push(format!("fleet {}{}", name(&FORMATIONS, *formation), members.iter().map(|m| format!(" {m}")).collect::<String>()));
    }
    out.push("end".into());
    out.join("\n")
}

pub fn read(text: &str) -> Result<Galaxy, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.first() != Some(&HEADER) { return Err("unsupported save version".into()); }
    if lines.last() != Some(&"end") { return Err("save is cut short".into()); }
    let body = &lines[1..lines.len() - 1];
    // Ship references can point forward, so the count is needed before parsing.
    let ships = body.iter().filter(|l| l.starts_with("ship ")).count();
    let mut g = Galaxy::new();
    g.sectors.clear();
    g.ships.clear();
    g.programs.clear();
    g.scripts = vec![None; ships];
    let mut header = false;
    for line in body {
        let p: Vec<&str> = line.split(' ').collect();
        match p[0] {
            "galaxy" if p.len() == 13 && !header => {
                header = true;
                let n = p[1..].iter().map(|x| number(x)).collect::<Result<Vec<_>, _>>()?;
                g.tick = n[0];
                g.credits = [n[1], n[2]];
                g.market_price = n[3].max(1);
                g.commodity_prices = [n[4].max(1), n[5].max(1), n[6].max(1), n[7].max(1)];
                g.delivered = [n[8], n[9], n[10], n[11]];
            }
            "sector" if p.len() >= 13 => g.sectors.push(read_sector(&p)?),
            "siege" if p.len() == 3 => {
                let id = index(p[1], g.sectors.len())?;
                g.sectors[id].siege = number(p[2])?;
            }
            "ship" if p.len() == 12 => {
                let (ship, program) = read_ship(&p, g.ships.len(), ships)?;
                g.ships.push(ship);
                g.programs.push(program);
            }
            "script" if p.len() >= 4 => {
                let id = index(p[1], ships)?;
                let mut vm = Script::parse(&p[3..].join(" "))?;
                vm.pc = index(p[2], vm.code.len())?;
                for op in &vm.code {
                    if let Instruction::Mine(s) | Instruction::Move(s) | Instruction::Supply(_, s, _) | Instruction::IfStock(_, s, _, _) = *op {
                        if s >= N { return Err("bad script sector".into()); }
                    }
                }
                g.scripts[id] = Some(vm);
            }
            "fleet" if p.len() >= 3 => {
                g.formations.push(lookup(&FORMATIONS, p[1])?);
                g.fleets.push(p[2..].iter().map(|m| index(m, ships)).collect::<Result<_, _>>()?);
            }
            _ => return Err(format!("bad line: {line}")),
        }
    }
    if !header || g.sectors.len() != N { return Err("save is missing data".into()); }
    if g.programs.iter().zip(&g.scripts).any(|(p, s)| matches!(p, Some(Program::Script(_))) != s.is_some()) { return Err("ship and script do not match".into()); }
    Ok(g)
}

fn read_sector(p: &[&str]) -> Result<Sector, String> {
    let mut policies = [None; 4];
    for (slot, text) in policies.iter_mut().zip(&p[9..13]) {
        *slot = optional(text, |t| {
            let (lo, hi) = t.split_once(':').ok_or("bad policy")?;
            let (lo, hi) = (number(lo)?, number(hi)?);
            if lo > hi { return Err("bad policy".into()); }
            Ok((lo, hi))
        })?;
    }
    Ok(Sector {
        owner: optional(p[1], |t| index(t, 2))?,
        siege: 0,
        ore: number(p[2])?,
        defense: number(p[3])?,
        reserve: optional(p[4], number)?,
        stock: [number(p[5])?, number(p[6])?, number(p[7])?, number(p[8])?],
        policies,
        plants: p[13..].iter().map(|t| lookup(&PLANTS, t)).collect::<Result<_, _>>()?,
    })
}

fn read_ship(p: &[&str], id: usize, ships: usize) -> Result<(Ship, Option<Program>), String> {
    let order = match p[10].split(':').collect::<Vec<_>>()[..] {
        ["idle"] => Order::Idle,
        ["mine", a, b] => Order::Mine(index(a, N)?, index(b, N)?),
        ["haul", c, a, b] => Order::Haul(good(c)?, index(a, N)?, index(b, N)?),
        ["attack", t] => Order::Attack(index(t, ships)?),
        ["move", s] => Order::Move(index(s, N)?),
        _ => return Err(format!("bad order {}", p[10])),
    };
    let program = match p[11].split(':').collect::<Vec<_>>()[..] {
        ["-"] => None,
        ["merchant"] => Some(Program::Merchant),
        ["network"] => Some(Program::Network),
        ["engage"] => Some(Program::Engage),
        ["script"] => Some(Program::Script(id)),
        ["mine", h] => Some(Program::Mine(index(h, N)?)),
        ["move", s] => Some(Program::Move(index(s, N)?)),
        ["supply", c, h, n] => Some(Program::Supply(good(c)?, index(h, N)?, number(n)?)),
        _ => return Err(format!("bad program {}", p[11])),
    };
    let ship = Ship {
        owner: index(p[1], 2)?,
        pos: index(p[2], N)?,
        class: lookup(&CLASSES, p[3])?,
        hull: number(p[4])?,
        shield: number(p[5])?,
        armor: number(p[6])?,
        weapon: number(p[7])?,
        cargo: optional(p[8], |t| {
            let (c, n) = t.split_once(':').ok_or("bad cargo")?;
            let n = number(n)?;
            if n > 20 { return Err("bad cargo".into()); }
            Ok((good(c)?, n))
        })?,
        delivering: index(p[9], 2)? == 1,
        order,
    };
    Ok((ship, program))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn busy() -> Galaxy {
        let mut g = Galaxy::new();
        g.credits[0] = 5000;
        g.sectors[0].stock = [50, 60, 200, 40];
        for line in ["build 1", "build 5", "policy 0 metal 10 20", "policy 1 metal 10 20", "reserve 0 9", "buy 0 fighter", "buy 0 frigate", "buy 0", "buy 0", "fleet create 2 3", "fleet formation 0 wedge", "merchant 0", "upgrade 2 weapon", "script 4 ifstock metal 0 10 2;wait;mine 0;supply parts 1 5;move 3;jump 1", "supply 5 parts 5 10", "fleet attack 0 1", "fortify 0"] {
            command(&mut g, &line.split(' ').collect::<Vec<_>>()).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
        g
    }

    #[test]
    fn restored_game_continues_identically() {
        let mut a = busy();
        for _ in 0..300 {
            let mut b = read(&write(&a)).unwrap();
            assert_eq!(write(&a), write(&b));
            a.step();
            b.step();
            assert_eq!(write(&a), write(&b));
        }
    }

    #[test]
    fn damaged_saves_are_rejected_or_playable() {
        let mut g = busy();
        for _ in 0..7 { g.step(); }
        let text = write(&g);
        let n = text.lines().count();
        for keep in 0..n {
            assert!(read(&text.lines().take(keep).collect::<Vec<_>>().join("\n")).is_err());
        }
        // Swap every token for hostile values: loading must fail cleanly or give a game that still runs.
        let tokens: Vec<&str> = text.split(' ').collect();
        for i in 0..tokens.len() {
            for bad in ["999", "-", "-1", "18446744073709551615", "", "mine:99:0", "x:y", "1000000000000"] {
                let mut t = tokens.clone();
                t[i] = bad;
                if let Ok(mut g) = read(&t.join(" ")) { for _ in 0..25 { g.step(); } }
            }
        }
        assert!(read("").is_err());
        assert!(read(&text.replace("save 2", "save 9")).is_err());
    }
}
