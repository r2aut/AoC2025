use std::{
    cmp::Ordering,
    collections::{HashSet, VecDeque},
    fmt::Display,
    io::BufRead,
    ops::{Index, IndexMut},
};

use anyhow::{Context, Result, bail};
use log::trace;
use regex::Regex;

/// A simple wrapper around a vector of booleans that represents an
/// *indicator* – the state of each button in a machine.  The indicator is
/// stored as a `Vec<bool>` but we expose it through a newtype so that we can
/// implement conversion and formatting traits without leaking the inner type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Indicator(Vec<bool>);
impl Indicator {
    fn new(length: usize) -> Self {
        Self(vec![false; length])
    }
    fn len(&self) -> usize {
        self.0.len()
    }
}
/// Implements `Display` to allow printing an indicator as a string of
/// `#` (true) and `.` (false).  This is convenient when debugging or when
/// the indicator needs to be part of a larger textual representation.
impl Display for Indicator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ind_str = self
            .0
            .iter()
            .map(|&i| if i { '#' } else { '.' })
            .collect::<String>();
        f.write_str(&ind_str)
    }
}
/// Parses an indicator from a string.  The expected format consists only of
/// `#` and `.` characters, where `#` means the bit is set (true) and `.`
/// means it is cleared (false).  Any other character results in an error.
impl TryFrom<&str> for Indicator {
    type Error = anyhow::Error;
    fn try_from(value: &str) -> std::prelude::v1::Result<Self, Self::Error> {
        let mut ind_vec = Vec::new();
        for ch in value.chars() {
            match ch {
                '#' => ind_vec.push(true),
                '.' => ind_vec.push(false),
                _ => bail!("Wrong char in indicator string: {}", ch),
            }
        }
        Ok(Indicator(ind_vec))
    }
}
/// Allows read‑only indexing into the indicator vector using the standard
/// `[]` syntax.
impl Index<usize> for Indicator {
    type Output = bool;

    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}
/// Allows mutable indexing into the indicator vector.  This is used by the
/// machine when a button is pressed to toggle individual bits.
impl IndexMut<usize> for Indicator {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}

// ---------------------------------------------------------------------------

/// Represents a single button.  The button stores the indices of the
/// indicator positions it toggles when pressed.  It is stored as a vector of
/// `usize` to keep ordering and enable easy conversion from a string.
#[derive(Debug, Clone)]
struct Button(Vec<usize>);
/// Formats the button as a comma separated list of indices wrapped in
/// parentheses, e.g. `(0,2,5)`.
impl Display for Button {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let num_strs = self
            .0
            .iter()
            .map(|&p| p.to_string())
            .collect::<Vec<String>>()
            .join(",");
        write!(f, "({})", num_strs)
    }
}

/// Parses a button from its textual representation.  The string must be a
/// comma‑separated list of unsigned integers without surrounding
/// parentheses (the regex that extracts the content handles them).
impl TryFrom<&str> for Button {
    type Error = anyhow::Error;

    fn try_from(value: &str) -> std::prelude::v1::Result<Self, Self::Error> {
        let bits: Vec<usize> = value
            .split(',')
            .map(|s| {
                s.parse::<usize>()
                    .with_context(|| format!("Parsing error for {}", s))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Button(bits))
    }
}

// ---------------------------------------------------------------------------

/// A jolt rating – simply an unsigned 32‑bit integer.
type Joltage = u32;

/// Stores a vector of `Joltage` values.  The wrapper exists to provide
/// convenient conversion and comparison helpers that are used by the machine
/// logic.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Joltages(Vec<Joltage>);
impl Joltages {
    fn new(length: usize) -> Self {
        Self(vec![0; length])
    }
    fn len(&self) -> usize {
        self.0.len()
    }
}
/// Formats a list of joltages as comma‑separated numbers.
impl Display for Joltages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let jolt_str = self
            .0
            .iter()
            .map(|j| j.to_string())
            .collect::<Vec<String>>()
            .join(",");
        f.write_str(&jolt_str)
    }
}
/// Parses a joltages vector from a string containing comma separated
/// unsigned integers.
impl TryFrom<&str> for Joltages {
    type Error = anyhow::Error;

    fn try_from(value: &str) -> std::prelude::v1::Result<Self, Self::Error> {
        let bits: Vec<Joltage> = value
            .split(',')
            .map(|s| {
                s.parse::<Joltage>()
                    .with_context(|| format!("Parsing error for {}", s))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Joltages(bits))
    }
}
/// Read‑only indexing into the joltages vector.
impl Index<usize> for Joltages {
    type Output = Joltage;

    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}
/// Mutable indexing into the joltages vector.
impl IndexMut<usize> for Joltages {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}
/// Enables ordering of `Joltages` by comparing each element in order.  The
/// comparison is lexicographic: the first differing element decides the
/// result.
impl PartialOrd for Joltages {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
/// Full ordering implementation used when a `Joltages` instance needs to be
/// stored in ordered collections.  It delegates to the lexicographic order
/// defined above.
impl Ord for Joltages {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let cmp_res: Vec<Ordering> = self
            .0
            .iter()
            .zip(other.0.iter())
            .map(|(a, b)| a.cmp(b))
            .collect();
        if cmp_res.contains(&Ordering::Greater) {
            Ordering::Greater
        } else if cmp_res.iter().all(|&o| o == Ordering::Equal) {
            Ordering::Equal
        } else {
            Ordering::Less
        }
    }
}

// ---------------------------------------------------------------------------

/// Represents a machine state during search – which buttons have been
/// pressed and the current indicator configuration.  This struct is used in
/// breadth‑first search to avoid revisiting states.
#[derive(Debug, Hash, PartialEq, Eq, Clone)]
struct State {
    buttons_pressed: Vec<usize>,
    indicator: Indicator,
}

/// The core machine model.  Each machine has an identifier, a target
/// indicator configuration, a list of buttons, and the desired joltages.
#[derive(Debug, Clone)]
struct Machine {
    id: usize,
    target_indicator: Indicator,
    indicator: Indicator,
    buttons: Vec<Button>,
    target_joltages: Joltages,
    joltages: Joltages,
}

impl Machine {
    fn new(
        id: usize,
        target_indicator: Indicator,
        buttons: Vec<Button>,
        target_joltages: Joltages,
    ) -> Self {
        Self {
            id,
            indicator: Indicator::new(target_indicator.len()),
            target_indicator,
            buttons,
            joltages: Joltages::new(target_joltages.len()),
            target_joltages,
        }
    }
    /// Presses the button at index `ind` and updates both the indicator and
    /// joltages accordingly.  Each position referenced by the button toggles
    /// its indicator bit (`true` ↔ `false`) and increments the corresponding
    /// joltage counter.
    fn press_button(&mut self, ind: &usize) {
        let btn = &self.buttons[*ind];
        for &pos in &btn.0 {
            self.indicator[pos] ^= true;
            self.joltages[pos] += 1;
        }
    }

    /// Finds the shortest sequence of button presses that transforms the
    /// machine's indicator into `target_indicator`.  It performs a breadth‑first
    /// search limited to `it_number` presses.  The function returns the
    /// number of presses in the optimal solution, or `None` if no such
    /// sequence exists within the limit.
    fn get_shortest_for_indicator(&mut self, it_number: usize) -> Option<usize> {
        let mut queue: VecDeque<(State, usize)> = VecDeque::new();
        // let button_indexes: Vec<usize> = (0..self.buttons.len()).collect();
        let mut visited = HashSet::new();
        for btn in 0..self.buttons.len() {
            let state = State {
                buttons_pressed: Vec::new(),
                indicator: Indicator::new(self.target_indicator.len()),
            };
            queue.push_back((state.clone(), btn));
            visited.insert((state, btn));
        }
        while let Some((mut state, btn)) = queue.pop_front() {
            self.indicator = state.indicator;
            self.press_button(&btn);
            state.buttons_pressed.push(btn);
            state.buttons_pressed.sort();
            state.indicator = self.indicator.clone();
            trace!(
                "Machine {} is proceing state {:?} => [{}]",
                self.id, state.buttons_pressed, state.indicator
            );
            if self.indicator == self.target_indicator {
                trace!(
                    "Machine {} target acheived {:?} => [{}]",
                    self.id, state.buttons_pressed, state.indicator
                );
                return Some(state.buttons_pressed.len());
            } else {
                for btn in 0..self.buttons.len() {
                    if !visited.contains(&(state.clone(), btn))
                        && state.buttons_pressed.len() <= it_number
                    {
                        queue.push_back((state.clone(), btn));
                        visited.insert((state.clone(), btn));
                    }
                }
            }
        }
        None
    }
}
/// Formats a machine as: `id: [target_indicator] button1 button2 ... {joltages}`.
impl Display for Machine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let butt_str = self
            .buttons
            .iter()
            .map(|b| format!("{}", b))
            .collect::<Vec<String>>()
            .join(" ");
        write!(
            f,
            "{}: [{}] {} {{{}}} ",
            self.id, self.target_indicator, butt_str, self.target_joltages
        )
    }
}

struct MachinesParser;
impl MachinesParser {
    fn try_from_aoc_reader(reader: impl BufRead) -> Result<Vec<Machine>> {
        trace!("Parsing from aoc reader started");
        let mut result = Vec::new();
        let indicator_pattern = Regex::new(r"\[([^\]]+)\]")?;
        let button_pattern = Regex::new(r"\(([\d,]+)\)")?;
        let joltage_pattern = Regex::new(r"\{([^}]+)\}")?;
        for (id, line) in reader.lines().enumerate() {
            let line = line?;

            // create indicator
            let indicator_str = &indicator_pattern
                .captures(&line)
                .context("Cannot find target indicatorin line: {line}")?[1];
            let target_indicator = Indicator::try_from(indicator_str)?;

            // create buttons
            let buttons: Vec<Button> = button_pattern
                .captures_iter(&line)
                .map(|cap| cap[1].try_into())
                .collect::<Result<Vec<_>>>()?;

            // create joltages
            let joltages_str = &joltage_pattern
                .captures(&line)
                .context("Cannot find target joltage in line: {line}")?[1];
            let target_joltages = Joltages::try_from(joltages_str)?;

            let machine = Machine::new(id, target_indicator, buttons, target_joltages);
            trace!("Machine: {}", machine);
            result.push(machine);
        }
        trace!("Parsing from aoc reader finished");
        Ok(result)
    }
}

fn part_one(mut machines: Vec<Machine>) -> Option<usize> {
    machines
        .iter_mut()
        .map(|m| {
            let s = m.get_shortest_for_indicator(20);
            trace!("Processed machine {} length: {:?}", m.id, s);
            s
        })
        .sum()
}

use std::collections::HashMap;

impl Machine {
    /// Минимальное число нажатий, чтобы получить target_joltages.
    fn get_shortest_for_joltages(&self) -> Option<usize> {
        let n = self.target_joltages.len();
        let m = self.buttons.len();

        // Для каждого подмножества кнопок (каждая нажата 0 или 1 раз):
        // эффект на счётчики и число нажатий. Группируем по маске чётности.
        let mut by_parity: HashMap<u64, Vec<(usize, Vec<i64>)>> = HashMap::new();
        for mask in 0u32..(1u32 << m) {
            let mut effect = vec![0i64; n];
            for (b, btn) in self.buttons.iter().enumerate() {
                if mask >> b & 1 == 1 {
                    for &pos in &btn.0 {
                        effect[pos] += 1;
                    }
                }
            }
            let parity = parity_key(&effect);
            by_parity
                .entry(parity)
                .or_default()
                .push((mask.count_ones() as usize, effect));
        }

        let target: Vec<i64> = (0..n).map(|i| self.target_joltages[i] as i64).collect();
        let mut memo: HashMap<Vec<i64>, Option<usize>> = HashMap::new();
        get_min_press_number(&target, &by_parity, &mut memo)
    }
}

/// Сжимает вектор в одно число u64, в котором i-й бит равен чётности v[i].
/// Это битовая маска чётности.
fn parity_key(v: &[i64]) -> u64 {
    v.iter()
        .enumerate()
        .fold(0u64, |acc, (i, &x)| acc | (((x & 1) as u64) << i))
}

/// Возвращает минимальное число нажатий кнопок, которое нужно,
/// чтобы получить вектор target (счётчики joltage с нуля).
/// Если это невозможно, возвращает None.
fn get_min_press_number(
    target: &[i64],
    by_parity: &HashMap<u64, Vec<(usize, Vec<i64>)>>,
    memo: &mut HashMap<Vec<i64>, Option<usize>>,
) -> Option<usize> {
    if target.iter().all(|&x| x == 0) {
        return Some(0);
    }
    if let Some(&cached) = memo.get(target) {
        return cached;
    }

    let mut best: Option<usize> = None;
    if let Some(candidates) = by_parity.get(&parity_key(target)) {
        for (presses, effect) in candidates {
            // эффект не должен превышать цель
            if effect.iter().zip(target).any(|(e, t)| e > t) {
                continue;
            }
            let half: Vec<i64> = target
                .iter()
                .zip(effect)
                .map(|(t, e)| (t - e) / 2)
                .collect();
            if let Some(sub) = get_min_press_number(&half, by_parity, memo) {
                let cost = presses + 2 * sub;
                if best.is_none_or(|b| cost < b) {
                    best = Some(cost);
                }
            }
        }
    }

    memo.insert(target.to_vec(), best);
    best
}

fn part_two(machines: Vec<Machine>) -> Option<i64> {
    machines
        .iter()
        .map(|m| {
            let s = m.get_shortest_for_joltages();
            trace!("Processed machine {} joltages length: {:?}", m.id, s);
            s.map(|v| v as i64)
        })
        .sum()
}

#[cfg(not(tarpaulin_include))]
pub fn solve(reader: impl BufRead) -> Result<(Option<String>, Option<String>)> {
    let mach = MachinesParser::try_from_aoc_reader(reader)?;

    let res1 = part_one(mach.clone()).map(|v| v.to_string());
    let res2 = part_two(mach.clone()).map(|v| v.to_string());

    Ok((res1, res2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const SAMPLE: &str = "\
[.##.] (3) (1,3) (2) (2,3) (0,2) (0,1) {3,5,4,7}
[...#.] (0,2,3,4) (2,3) (0,4) (0,1,2) (1,2,3,4) {7,5,12,7,2}
[.###.#] (0,1,2,3,4) (0,3,4) (0,1,2,4,5) (1,2) {10,11,11,5,10,5}";

    #[test]
    fn test_part_one_example() {
        let cursor = Cursor::new(SAMPLE);
        let machines = MachinesParser::try_from_aoc_reader(cursor).expect("parse");
        let result = part_one(machines.clone());
        assert_eq!(result, Some(7));
    }

    #[test]
    fn test_part_two_example() {
        let cursor = Cursor::new(SAMPLE);
        let machines = MachinesParser::try_from_aoc_reader(cursor).expect("parse");
        let result = part_two(machines.clone());
        assert_eq!(result, Some(33));
    }
}
