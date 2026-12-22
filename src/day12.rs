/// Day 12: Christmas Tree Farm
///
/// <https://adventofcode.com/2025/day/12>
use anyhow::{Context, Result};
use std::{
    fmt::{Display, Write},
    io::BufRead,
};

/// Presents in a very weird shapes for all the young Elves
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Present {
    grid: Vec<Vec<bool>>,
    height: usize,
    width: usize,
    id: usize,
    state: usize,
}
impl Present {
    /// Число занятых клеток фигуры
    fn area(&self) -> usize {
        self.grid.iter().flatten().filter(|&&b| b).count()
    }

    /// Construct Present from string (in AoC format)
    fn try_from(id: usize, value: &str) -> Result<Self> {
        let mut res = Vec::new();
        for line in value.lines() {
            let l = line
                .chars()
                .map(|ch| match ch {
                    '#' => Ok(true),
                    '.' => Ok(false),
                    _ => {
                        anyhow::bail!("Invalid character in input")
                    }
                })
                .collect::<Result<Vec<bool>>>()?;
            res.push(l);
        }
        Ok(Present {
            height: res.len(),
            width: res[0].len(),
            grid: res,
            id,
            state: 0,
        })
    }
}
impl Display for Present {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for row in &self.grid {
            let line: String = row.iter().map(|&b| if b { '#' } else { '.' }).collect();
            writeln!(f, "{line}")?;
        }
        Ok(())
    }
}

///Regions to place Presents
#[derive(Debug, Clone)]
struct Region {
    grid: Vec<Vec<bool>>,
    row_num: usize,
    col_num: usize,
    present_numers: Vec<usize>,
}
impl Region {
    /// Проверка по площади (схема из статьи baerentsen.space): полноценную
    /// упаковку решать не нужно. Регион засчитывается, если суммарной площади
    /// требуемых фигур хватает, т.е. `width * height >= sum(count_i * area_i)`.
    fn fits(&self, presents: &[Present]) -> bool {
        let needed: usize = self
            .present_numers
            .iter()
            .enumerate()
            .map(|(n, &count)| {
                if count > 0 {
                    count * presents[n].area()
                } else {
                    0
                }
            })
            .sum();
        self.row_num * self.col_num >= needed
    }
}
impl Display for Region {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}:", self.col_num, self.row_num)?;
        for n in &self.present_numers {
            write!(f, " {}", n)?;
        }
        writeln!(f)?;
        for row in &self.grid {
            for &i in row {
                if i {
                    f.write_char('#')?;
                } else {
                    f.write_char('.')?;
                }
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

/// Function to read Presents and Regions from stream (AoC format)
fn read_data(mut reader: impl BufRead) -> Result<(Vec<Present>, Vec<Region>)> {
    let mut buf = String::new();
    reader.read_to_string(&mut buf)?;

    let mut presents = Vec::new();
    let mut regions = Vec::new();

    // Разбиваем по \n\n (используем .trim(), чтобы отсечь пустые строки в конце файла)
    for block in buf.trim().split("\n\n") {
        // Проверяем, к какому варианту относится блок (по первой строке)
        let (first_line, rest) = block.split_once('\n').unwrap_or((block, ""));
        if first_line.trim().ends_with(':') {
            // Вариант с Present (например, "1:\n###\n..#")
            let present_number = first_line
                .trim()
                .trim_suffix(':')
                .parse::<usize>()
                .with_context(|| format!("неверный номер подарка: {}", first_line))?;
            anyhow::ensure!(
                present_number == presents.len(),
                "порядок подарков нарушен: ожидался #{}, получен #{present_number}",
                presents.len()
            );
            let present = Present::try_from(present_number, rest)?;
            presents.push(present);
        } else {
            // Не Present — разбиваем блок построчно и матчим Region_header
            for line in block.lines() {
                let (header, nums_part) = line
                    .split_once(':')
                    .with_context(|| format!("ожидалось ':' в строке: {line}"))?;

                // Разбиваем заголовок строки на ширина и высоту
                let (w_str, h_str) = header
                    .trim()
                    .split_once('x')
                    .with_context(|| format!("неверный заголовок региона: {header}"))?;
                let col_num: usize = w_str.parse().context("ошибка парсинга ширины")?;
                let row_num: usize = h_str.parse().context("ошибка парсинга высоты")?;

                // Получаем ленивый итератор по второй части строки
                let nums_iter = nums_part.split_whitespace().map(|s| {
                    s.parse::<usize>()
                        .with_context(|| format!("не число: '{s}'"))
                });

                // Обрабатываем регион и итератор на месте
                let region = Region {
                    grid: vec![vec![false; col_num]; row_num],
                    row_num,
                    col_num,
                    present_numers: nums_iter.collect::<Result<Vec<usize>>>()?,
                };
                regions.push(region);
            }
        }
    }
    Ok((presents, regions))
}

/// Solve part one
fn part1(regions: &[Region], presents: &[Present]) -> usize {
    let mut count = 0;
    for region in regions {
        if region.fits(presents) {
            count += 1;
        }
    }
    count
}

#[cfg(not(tarpaulin_include))]
pub fn solve(reader: impl BufRead) -> Result<(Option<String>, Option<String>)> {
    let (presents, regions) = read_data(reader)?;

    let res1 = part1(&regions, &presents).to_string();
    Ok((Some(res1), None))
}

#[cfg(test)]
mod test {
    use super::*;
    use std::io::BufReader;

    /// Реальный пример входа, вкомпилированный на этапе компиляции
    /// (путь относительно этого файла, поэтому не зависит от текущей директории).
    const SAMPLE: &str = "\
0:
###
##.
##.

1:
###
##.
.##

2:
.##
###
##.

3:
##.
###
##.

4:
###
#..
###

5:
###
.#.
###

4x4: 0 0 0 0 2 0
12x5: 1 0 1 0 2 2
12x5: 1 0 1 0 3 2
"; //include_str!("../../inputs/day12t.txt");

    fn parse(input: &str) -> (Vec<Present>, Vec<Region>) {
        read_data(BufReader::new(input.as_bytes())).expect("ошибка разбора входа")
    }

    /// Собирает фигуру из строк символа '#'/'.' — без escape-последовательностей.
    fn present(rows: &[&str]) -> Present {
        let grid: Vec<Vec<bool>> = rows
            .iter()
            .map(|row| row.chars().map(|c| c == '#').collect())
            .collect();
        let height = rows.len();
        let width = rows[0].len();
        Present {
            grid,
            height,
            width,
            id: 0,
            state: 0,
        }
    }

    /// Собирает регион: ширина w, высота h и требуемое число фигур по индексам.
    fn region(w: usize, h: usize, counts: &[usize]) -> Region {
        Region {
            grid: vec![vec![false; w]; h],
            row_num: h,
            col_num: w,
            present_numers: counts.to_vec(),
        }
    }

    // ---------- Разбор входа (read_data) ----------

    #[test]
    fn test_day12_parses_six_presents_and_three_regions() {
        let (presents, regions) = parse(SAMPLE);
        assert_eq!(presents.len(), 6);
        assert_eq!(regions.len(), 3);
    }

    #[test]
    fn test_day12_parses_region_geometry_and_requirements() {
        let (_, regions) = parse(SAMPLE);
        // 4x4: 0 0 0 0 2 0
        assert_eq!((regions[0].col_num, regions[0].row_num), (4, 4));
        assert_eq!(regions[0].present_numers, vec![0, 0, 0, 0, 2, 0]);
        // 12x5: 1 0 1 0 2 2
        assert_eq!((regions[1].col_num, regions[1].row_num), (12, 5));
        assert_eq!(regions[1].present_numers, vec![1, 0, 1, 0, 2, 2]);
        // 12x5: 1 0 1 0 3 2
        assert_eq!((regions[2].col_num, regions[2].row_num), (12, 5));
        assert_eq!(regions[2].present_numers, vec![1, 0, 1, 0, 3, 2]);
    }

    #[test]
    fn test_day12_parses_present_shapes() {
        let (presents, _) = parse(SAMPLE);
        // Все фигуры примера — 3x3 с 7 занятыми клетками
        for p in &presents {
            assert_eq!(p.area(), 7);
            assert_eq!((p.height, p.width), (3, 3));
        }
    }

    // ---------- Проверка по площади (Region::fits) ----------

    #[test]
    fn test_day12_fits_when_area_is_exactly_enough() {
        // Регион 7x1 (площадь 7), нужна ровно одна 7-клеточная фигура:
        // граничный случай площадь == требуется засчитывается.
        let presents = vec![present(&["###", "##.", "##."])];
        assert!(region(7, 1, &[1]).fits(&presents));
    }

    #[test]
    fn test_day12_not_fits_when_area_is_insufficient() {
        // Регион 3x3 (площадь 9), нужно две 7-клеточные фигуры (14 > 9)
        let presents = vec![present(&["###", "##.", "##."])];
        assert!(!region(3, 3, &[2]).fits(&presents));
    }

    #[test]
    fn test_day12_fits_when_area_is_more_than_enough() {
        let presents = vec![present(&["###", "##.", "##."])];
        assert!(region(4, 4, &[1]).fits(&presents));
    }

    #[test]
    fn test_day12_fits_when_nothing_is_required() {
        // Все нули: ничего не требуется — регион всегда «помещается»
        assert!(region(3, 3, &[0, 0, 0]).fits(&[]));
    }

    #[test]
    fn test_day12_not_fits_when_shape_is_larger_than_region() {
        // Фигура 4x4 (16 клеток) в регионе 3x3 (9): без паники, просто «не влезает»
        let presents = vec![present(&["####", "####", "####", "####"])];
        assert!(!region(3, 3, &[1]).fits(&presents));
    }

    #[test]
    fn test_day12_fits_sums_areas_of_different_shapes() {
        let presents = vec![
            present(&["###", "##.", "##."]), // 7 клеток
            present(&["###", "#.."]),        // 4 клетки
            present(&["#"]),                 // 1 клетка
        ];
        // 4x4 = 16; требуется 7 + 4 + 1 = 12 <= 16 -> помещается
        assert!(region(4, 4, &[1, 1, 1]).fits(&presents));
        // требуется 3*7 = 21 > 16 -> не помещается
        assert!(!region(4, 4, &[3, 0, 0]).fits(&presents));
    }

    // ---------- Сквозной расчёт части 1 ----------

    #[test]
    fn test_day12_end_to_end_sample_yields_three_regions() {
        let (presents, regions) = parse(SAMPLE);
        let count = regions.iter().filter(|r| r.fits(&presents)).count();
        // 4x4 требует 14 <= 16; 12x5 требует 42 <= 60; 12x5 требует 49 <= 60
        assert_eq!(count, 3);
    }
}
