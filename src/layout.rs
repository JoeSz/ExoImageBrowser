// Where the pictures lie in the grid. Only numbers; the window draws what `visible` gives.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Rows that fill the width, every picture whole.
    Rows,
    /// Cells of one size, like in Explorer or Dolphin.
    Grid,
    /// Columns of one width, every picture whole, the next one always into the shortest column.
    Columns,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub view: View,
    pub width: f32,
    /// Height of a row, of the picture in a card, of the picture in the list; width of a column.
    pub size: f32,
    pub gap: f32,
    /// Height of the file name below a picture; 0: no names.
    pub label: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// Space around the picture in a card of the grid, both sides together.
pub const CARD_SPACE: f32 = 10.0;
/// Space above and below the picture in a line of the list.
const LIST_SPACE: f32 = 6.0;

#[derive(Debug, Default)]
pub struct Arranged {
    tiles: Vec<Rect>,
    rows: Vec<Row>,
    /// Only in columns: the column of every picture. There are no rows then.
    columns: Vec<usize>,
    tallest: f32,
    height: f32,
}

#[derive(Debug)]
struct Row {
    y: f32,
    bottom: f32,
    tiles: Range<usize>,
}

/// `ratios`: width / height of every picture. `groups`: where groups begin, each of them in a row of its own; empty:
/// there are none.
pub fn arrange(shape: Shape, ratios: &[f32], groups: &[usize]) -> Arranged {
    // (A group that is spread over columns is none.)
    let in_rows = !groups.is_empty() && shape.view == View::Columns;
    let shape = if in_rows { Shape { view: View::Rows, ..shape } } else { shape };
    let Shape { view, width, size, gap, label } = shape;
    let mut out = Arranged { tiles: Vec::with_capacity(ratios.len()), ..Arranged::default() };
    if ratios.is_empty() {
        return out;
    }
    let inner = (width - 2.0 * gap).max(1.0);
    if view == View::Columns {
        return in_columns(shape, inner, ratios);
    }
    let columns = match view {
        View::Grid => (((inner + gap) / (size + CARD_SPACE + gap)) as usize).max(1),
        _ => 1,
    };
    let mut y = gap;
    let mut first = 0;
    while first < ratios.len() {
        let end =
            groups.get(groups.partition_point(|start| *start <= first)).map_or(ratios.len(), |end| *end);
        let end = end.min(ratios.len());
        let (count, height) = match view {
            View::Rows => fill_row(&ratios[first..end], inner, size, gap),
            View::Grid => (columns.min(end - first), size + CARD_SPACE),
            View::List | View::Columns => (1, size + LIST_SPACE),
        };
        // The cards have one size; the free place is spread between them.
        let card = size + CARD_SPACE;
        let free = ((inner - card * columns as f32) / columns as f32).max(0.0);
        let mut x = if view == View::Grid { gap + free / 2.0 } else { gap };
        let between = if view == View::Grid { free } else { gap };
        for ratio in &ratios[first..first + count] {
            let tile = match view {
                View::Rows => height * usable(*ratio),
                View::Grid => card,
                View::List | View::Columns => inner,
            };
            let below = if view == View::List { 0.0 } else { label };
            out.tiles.push(Rect { x, y, width: tile, height: height + below });
            x += tile + between;
        }
        let bottom = y + out.tiles[first].height;
        out.rows.push(Row { y, bottom, tiles: first..first + count });
        y = bottom
            + match view {
                View::Rows => gap,
                View::Grid => 2.0 * gap,
                View::List | View::Columns => 0.0,
            };
        first += count;
        if first == end && end < ratios.len() {
            y += 2.0 * gap;
        }
    }
    out.height = if view == View::List { y + gap } else { y };
    out
}

fn in_columns(shape: Shape, inner: f32, ratios: &[f32]) -> Arranged {
    let Shape { size, gap, label, .. } = shape;
    let count = (((inner + gap) / (size + gap)) as usize).max(1);
    let width = (inner - gap * (count - 1) as f32) / count as f32;
    let mut ends = vec![gap; count];
    let mut out = Arranged { tiles: Vec::with_capacity(ratios.len()), ..Arranged::default() };
    for ratio in ratios {
        let column = (0..count).min_by(|a, b| ends[*a].total_cmp(&ends[*b])).unwrap_or(0);
        // (A very tall one is cut, or it would fill the window alone.)
        let height = (width / usable(*ratio)).min(width * 3.0) + label;
        let x = gap + column as f32 * (width + gap);
        out.tiles.push(Rect { x, y: ends[column], width, height });
        out.columns.push(column);
        out.tallest = out.tallest.max(height);
        ends[column] += height + gap;
    }
    out.height = ends.into_iter().fold(0.0, f32::max);
    out
}

/// A damaged file has no size of its own; a panorama still gets a strip that can be hit.
fn usable(ratio: f32) -> f32 {
    if ratio.is_finite() && ratio > 0.0 {
        ratio.clamp(0.1, 12.0)
    } else {
        1.5
    }
}

/// How many pictures go into a row, and how high it is. The last row keeps the wanted height.
fn fill_row(ratios: &[f32], inner: f32, size: f32, gap: f32) -> (usize, f32) {
    let mut sum = 0.0;
    for (n, ratio) in ratios.iter().enumerate() {
        sum += usable(*ratio);
        let free = inner - gap * n as f32;
        if sum * size >= free {
            return (n + 1, free / sum);
        }
    }
    (ratios.len(), size)
}

impl Arranged {
    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn tile(&self, i: usize) -> Option<Rect> {
        self.tiles.get(i).copied()
    }

    /// The pictures that are at least partly between `top` and `top + height`.
    pub fn visible(&self, top: f32, height: f32) -> Range<usize> {
        if !self.columns.is_empty() {
            // The next one begins where the shortest column ends: never above the one before it.
            let from = self.tiles.partition_point(|tile| tile.y < top - self.tallest);
            let to = self.tiles.partition_point(|tile| tile.y <= top + height);
            return from.min(to)..to;
        }
        let from = self.rows.partition_point(|row| row.bottom < top);
        let to = self.rows.partition_point(|row| row.y <= top + height);
        if from >= to {
            return 0..0;
        }
        self.rows[from].tiles.start..self.rows[to - 1].tiles.end
    }

    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        let near = if self.columns.is_empty() {
            self.rows.get(self.rows.partition_point(|row| row.bottom < y))?.tiles.clone()
        } else {
            self.visible(y, 0.0)
        };
        near.into_iter().find(|i| {
            let tile = self.tiles[*i];
            x >= tile.x && x <= tile.x + tile.width && y >= tile.y && y <= tile.y + tile.height
        })
    }

    /// What a rectangle drawn with the mouse touches.
    pub fn within(&self, rect: Rect) -> Vec<usize> {
        self.visible(rect.y, rect.height)
            .filter(|i| {
                let tile = self.tiles[*i];
                tile.x < rect.x + rect.width
                    && tile.x + tile.width > rect.x
                    && tile.y < rect.y + rect.height
                    && tile.y + tile.height > rect.y
            })
            .collect()
    }

    /// The arrow keys: up and down go to the nearest picture of the next row.
    pub fn beside(&self, i: usize, direction: Direction) -> usize {
        let last = self.tiles.len().saturating_sub(1);
        if !self.columns.is_empty() && i <= last {
            return self.beside_in_columns(i, direction);
        }
        match direction {
            Direction::Left => i.saturating_sub(1),
            Direction::Right => (i + 1).min(last),
            Direction::Up => self.rows_away(i, -1),
            Direction::Down => self.rows_away(i, 1),
        }
    }

    fn beside_in_columns(&self, i: usize, direction: Direction) -> usize {
        let column = self.columns[i];
        let same = |j: &usize| self.columns[*j] == column;
        let middle = |i: usize| self.tiles[i].y + self.tiles[i].height / 2.0;
        let nearest = |column: usize| {
            let there = (0..self.tiles.len()).filter(|j| self.columns[*j] == column);
            let far = |j: &usize| (middle(*j) - middle(i)).abs();
            there.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(i)
        };
        match direction {
            Direction::Up => (0..i).rev().find(same).unwrap_or(i),
            Direction::Down => (i + 1..self.tiles.len()).find(same).unwrap_or(i),
            Direction::Left => column.checked_sub(1).map_or(i, nearest),
            Direction::Right => nearest(column + 1),
        }
    }

    /// Page up and page down in a window of this height.
    pub fn page(&self, i: usize, down: bool, height: f32) -> usize {
        if !self.columns.is_empty() && i < self.tiles.len() {
            let (direction, start) = (if down { Direction::Down } else { Direction::Up }, self.tiles[i].y);
            let mut to = i;
            loop {
                let next = self.beside_in_columns(to, direction);
                let far = (self.tiles[next].y - start).abs() > height * 0.9;
                if next == to || (far && to != i) {
                    return to;
                }
                to = next;
            }
        }
        let row = self.row_of(i);
        let tall = self.rows.get(row).map_or(1.0, |row| (row.bottom - row.y).max(1.0));
        let count = ((height / tall) as isize - 1).max(1);
        self.rows_away(i, if down { count } else { -count })
    }

    fn row_of(&self, i: usize) -> usize {
        self.rows.partition_point(|row| row.tiles.end <= i)
    }

    fn rows_away(&self, i: usize, by: isize) -> usize {
        let row = self.row_of(i);
        let to = row.saturating_add_signed(by).min(self.rows.len().saturating_sub(1));
        if to == row || i >= self.tiles.len() {
            return i;
        }
        let middle = |i: usize| self.tiles[i].x + self.tiles[i].width / 2.0;
        let wanted = middle(i);
        let nearest =
            |a: &usize, b: &usize| (middle(*a) - wanted).abs().total_cmp(&(middle(*b) - wanted).abs());
        self.rows[to].tiles.clone().min_by(nearest).unwrap_or(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATIOS: [f32; 7] = [1.5, 1.33, 0.75, 1.78, 0.67, 1.0, 1.5];

    fn shape(view: View) -> Shape {
        Shape { view, width: 1000.0, size: 170.0, gap: 7.0, label: 0.0 }
    }

    fn many(n: usize) -> Vec<f32> {
        (0..n).map(|i| RATIOS[i % RATIOS.len()]).collect()
    }

    #[test]
    fn every_full_row_fills_the_width_and_the_last_is_not_stretched() {
        let all = arrange(shape(View::Rows), &many(100), &[]);
        for (n, row) in all.rows.iter().enumerate() {
            let end = all.tiles[row.tiles.end - 1];
            let height = row.bottom - row.y;
            if n + 1 < all.rows.len() {
                assert!((end.x + end.width - 993.0).abs() < 0.5, "row {n} ends at {}", end.x + end.width);
                assert!(height <= 170.0 && height > 90.0, "row {n} is {height} high");
            } else {
                assert_eq!(height, 170.0);
            }
        }
        let alone = arrange(shape(View::Rows), &[1.5], &[]);
        assert_eq!(alone.tile(0), Some(Rect { x: 7.0, y: 7.0, width: 255.0, height: 170.0 }));
    }

    #[test]
    fn cards_have_one_size_and_stand_in_columns() {
        let all = arrange(Shape { label: 40.0, ..shape(View::Grid) }, &many(12), &[]);
        assert_eq!(all.rows[0].tiles.len(), 5);
        assert!(all.tiles.iter().all(|t| (t.width, t.height) == (180.0, 220.0)));
        assert_eq!((all.tiles[1].x, all.tiles[4].x), (all.tiles[6].x, all.tiles[9].x));
        // As much free place on the left as on the right.
        assert!((all.tiles[0].x + all.tiles[4].x + 180.0 - 1000.0).abs() < 0.5);
    }

    #[test]
    fn columns_are_filled_evenly_and_the_arrows_follow_them() {
        let all = arrange(shape(View::Columns), &many(100), &[]);
        let width = all.tiles[0].width;
        assert!(all.tiles.iter().all(|t| t.width == width && t.x + t.width < 993.5));
        assert!(all.tiles.windows(2).all(|two| two[0].y <= two[1].y));
        // No two lie on each other.
        for (i, a) in all.tiles.iter().enumerate() {
            let under = |b: &Rect| b.x == a.x && b.y < a.y + a.height && a.y < b.y + b.height;
            assert_eq!(all.tiles.iter().filter(|b| under(b)).count(), 1, "{i}");
            assert_eq!(all.at(a.x + 2.0, a.y + a.height - 2.0), Some(i));
        }
        let down = all.beside(3, Direction::Down);
        assert!(all.tiles[down].x == all.tiles[3].x && all.beside(down, Direction::Up) == 3);
        let right = all.beside(3, Direction::Right);
        assert!(all.tiles[right].x > all.tiles[3].x);
        assert_eq!(all.beside(0, Direction::Left), 0);
        let far = all.page(0, true, 800.0);
        assert!(all.tiles[far].y > 300.0 && all.tiles[far].y <= 807.0);
        assert_eq!(all.page(far, false, 5000.0), 0);
    }

    #[test]
    fn down_goes_to_the_nearest_of_the_next_row() {
        let all = arrange(shape(View::Rows), &many(100), &[]);
        for i in all.rows[0].tiles.clone() {
            let down = all.beside(i, Direction::Down);
            assert!(all.rows[1].tiles.contains(&down));
            let middle = all.tiles[i].x + all.tiles[i].width / 2.0;
            let to = all.tiles[down];
            assert!((to.x + to.width / 2.0 - middle).abs() <= to.width, "from {i} to {down}");
        }
        assert_eq!(all.beside(0, Direction::Up), 0);
        assert_eq!(all.beside(99, Direction::Right), 99);
        assert_eq!(all.beside(0, Direction::Left), 0);
        assert!(all.page(0, true, 800.0) > all.beside(0, Direction::Down));
    }

    #[test]
    fn visible_of_10000_is_only_the_screen() {
        for view in [View::Rows, View::Grid, View::Columns, View::List] {
            let all = arrange(shape(view), &many(10_000), &[]);
            let seen = all.visible(all.height() / 2.0, 800.0);
            assert!(!seen.is_empty() && seen.len() < 60, "{view:?}: {}", seen.len());
            assert_eq!(all.visible(0.0, 800.0).start, 0);
            assert_eq!(all.visible(all.height() - 800.0, 800.0).end, 10_000);
        }
    }

    #[test]
    fn what_the_mouse_hits() {
        let all = arrange(shape(View::Rows), &many(50), &[]);
        for i in [0, 3, 17, 49] {
            let tile = all.tile(i).unwrap();
            assert_eq!(all.at(tile.x + 3.0, tile.y + 3.0), Some(i));
        }
        assert_eq!(all.at(3.0, 50.0), None);
        assert_eq!(all.at(500.0, all.height() + 50.0), None);
        let (a, b) = (all.tile(0).unwrap(), all.tile(1).unwrap());
        let rect = Rect { x: a.x + 5.0, y: 0.0, width: b.x - a.x, height: 60.0 };
        assert_eq!(all.within(rect), [0, 1]);
    }

    #[test]
    fn odd_things() {
        let empty = arrange(shape(View::Rows), &[], &[]);
        assert_eq!(empty.height(), 0.0);
        assert!(empty.visible(0.0, 500.0).is_empty());
        assert_eq!(empty.beside(0, Direction::Down), 0);
        // A damaged file, a panorama, a window that is hardly there.
        let all = arrange(Shape { width: 10.0, ..shape(View::Rows) }, &[f32::NAN, 0.0, 40.0], &[]);
        assert_eq!(all.rows.len(), 3);
        assert!(all.tiles.iter().all(|t| t.width > 0.0 && t.height > 0.0));
    }

    #[test]
    fn every_group_begins_a_row() {
        for view in [View::Grid, View::Rows, View::Columns, View::List] {
            let all = arrange(shape(view), &many(12), &[0, 2, 9]);
            let y = |i: usize| all.tile(i).unwrap().y;
            assert!(y(0) == y(1) || view == View::List);
            assert!(
                y(2) > y(1) && y(9) > y(8) && all.tile(2).unwrap().x == all.tile(0).unwrap().x,
                "{view:?}"
            );
            assert_eq!(all.beside(1, Direction::Right), 2);
            assert!(all.height() > y(11));
        }
    }
}
