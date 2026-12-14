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
impl Index<usize> for Indicator {
    type Output = bool;

    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}
impl IndexMut<usize> for Indicator {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}

// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Button(Vec<usize>);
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

type Joltage = u32;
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
impl Index<usize> for Joltages {
    type Output = Joltage;

    fn index(&self, index: usize) -> &Self::Output {
        &self.0[index]
    }
}
impl IndexMut<usize> for Joltages {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.0[index]
    }
}
impl PartialOrd for Joltages {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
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

#[derive(Debug, Hash, PartialEq, Eq, Clone)]
struct State {
    buttons_pressed: Vec<usize>,
    indicator: Indicator,
}

// #[derive(Debug, Hash, PartialEq, Eq, Clone)]
// struct JState {
//     buttons_pressed: Vec<usize>,
//     joltages: Joltages,
// }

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
    fn press_button(&mut self, ind: &usize) {
        let btn = &self.buttons[*ind];
        for &pos in &btn.0 {
            self.indicator[pos] ^= true;
            self.joltages[pos] += 1;
        }
    }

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

    #[allow(unused)]
    fn get_shortest_for_joltages(&mut self, it_number: usize) -> Option<usize> {
        todo!()
    }
}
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

#[allow(unused)]
fn part_two(mut machines: Vec<Machine>) -> Option<i64> {
    None
}

#[cfg(not(tarpaulin_include))]
pub fn solve(reader: impl BufRead) -> Result<(Option<String>, Option<String>)> {
    let mach = MachinesParser::try_from_aoc_reader(reader)?;

    let res1 = part_one(mach.clone()).map(|v| v.to_string());
    let res2 = part_two(mach.clone()).map(|v| v.to_string());

    Ok((res1, res2))
}
