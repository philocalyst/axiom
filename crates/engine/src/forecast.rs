//! A forecast is the books read with many futures (DESIGN §4).
//!
//! What happened is the same on every path, and so is what is promised: the planned flows of contracts and open
//! claims. What nobody promised, the spending and the income no contract keeps, is not the same from one month to the
//! next. So it is resampled, as v5's bands resampled spending: each path draws, for every kind of flow, one month of
//! the last stretch of history to repeat in each coming month (DESIGN §4 extends the bootstrap to income). A block is
//! a whole month, so what happens together stays together, and a month is replayed day by day, so the balance in the
//! middle of it is as honest as the one at its end.
//!
//! The paths are the 64 lanes of one amount, `Lanes<64>`. Balances are the same prefix sums as the books', and a
//! question about the future ("does any path overdraw?") is a mask over them, not a second engine.
//!
//! What is the same on every path is not copied onto every path. The books and the promises are summed once, as exact
//! quanta, and only what the paths draw differently is summed in lanes: a balance on a path is the exact balance and
//! the path's own drawings, which is the sum of the same flows in a different order. And what each path draws is a
//! function of the seed and the number of the draw alone, so the months and kinds of flow are drawn on every core at
//! once, and each path has the numbers it would have had drawn one after another.

use axiom_core::{Day, Knowledge, Lanes, Qty, Ratio, par};

use crate::flows::{Admit, Flows, Modality, Place, Purpose, Row, Unit};
use crate::positions::{Key, Positions};

/// The number of futures a forecast follows: one lane each, and one bit each in a mask.
pub const PATHS: usize = 64;

/// One amount on each path.
pub type Paths = Lanes<PATHS>;

/// Flows resampled from fewer months than this say too little about how they vary, so they are left out (v5).
pub const MIN_HISTORY_MONTHS: usize = 3;

/// The last stretch of history drawn from: older months describe another life than the one being forecast.
const MAX_HISTORY_MONTHS: usize = 12;

const LOW: Ratio = Ratio { num: 1, den: 10 };
const MIDDLE: Ratio = Ratio { num: 1, den: 2 };
const HIGH: Ratio = Ratio { num: 9, den: 10 };

/// A balance is below zero when it is at most this: a quantum short.
const SHORT: Paths = Lanes([-1; PATHS]);

/// What a forecast takes of a book besides its flows.
#[derive(Clone, Copy, Debug)]
pub struct Spec<'a> {
    /// The day the books end: flows through it happened, and the forecast begins after it.
    pub frontier: Day,
    /// The last day forecast.
    pub horizon: Day,
    /// The unit money in hand and the resampled flows are counted in.
    pub unit: Unit,
    pub names: Names<'a>,
}

/// What the dice read of each place and each unit, by number: a word that follows from its name alone. A place that a
/// system declares numbers every place after it anew, so dice that read the numbers would draw other futures for every
/// book each time a system changed; the names do not move.
#[derive(Clone, Copy, Debug)]
pub struct Names<'a> {
    pub places: &'a [u64],
    pub units: &'a [u64],
}

/// How money in hand might go, on each of [`PATHS`] paths, from the frontier to the horizon.
#[derive(Clone, Debug)]
pub struct Outlook {
    frontier: Day,
    /// Money in hand at the end of each day from the frontier on.
    balances: Vec<Paths>,
    /// The months of history the paths were drawn from: none when there were too few to say how it varies.
    history_months: usize,
}

/// Where money in hand stands at the end of a month, across the paths.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Month {
    /// The month's last day, or the horizon's if that comes first.
    pub end: Day,
    pub p10: Qty,
    pub p50: Qty,
    pub p90: Qty,
    /// How many paths are below zero on some day of the month.
    pub overdrawn: u32,
}

/// The paths that go below zero, and the first day any does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Overdraft {
    pub paths: u32,
    pub first: Day,
}

/// What can be spent now and leave nine paths in ten at or above zero on every day to the horizon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Safe {
    pub amount: Qty,
    /// The day the path that sets the limit is lowest: the tightest day.
    pub lowest: Day,
}

/// The forecast of `flows` to `spec.horizon`. `in_hand` says which places count as money in hand; `unplanned` which
/// actual flows nobody planned and so are resampled (by row), and the top-level purpose each belongs to; and `sits`
/// where the money tied to an envelope sits (its `via`), so that money held for it is not counted as in hand.
pub fn forecast(
    flows: &Flows<Qty>,
    spec: Spec,
    in_hand: impl Fn(Place) -> bool + Sync,
    unplanned: impl Fn(usize) -> Option<Purpose>,
    sits: impl Fn(Place) -> Option<Place>,
) -> Outlook {
    let history = History::read(flows, &spec, unplanned);
    let drawn = Flows::new(history.expected(&spec, &SplitMix::seeded(flows, spec.names)));
    // Only the money in hand is asked about, so only its positions are built.
    let held = |key: Key| key.unit == spec.unit && in_hand(key.place);
    let certain = Positions::of(&moved(flows, sits), Admit::FORECAST, held);
    let uncertain = Positions::of(&drawn, Admit::FORECAST, held);
    let mut places: Vec<Place> = certain.keys().iter().chain(uncertain.keys()).map(|key| key.place).collect();
    places.sort();
    places.dedup();
    // Each day's balance is its own element of the output, found by binary searches in positions nobody changes.
    let mut balances = vec![Paths::ZERO; (spec.horizon.0 - spec.frontier.0 + 1).max(0) as usize];
    par::fill(&mut balances, |i, balance| {
        let day = spec.frontier.add_days(i as i32);
        let on = |place| Paths::exact(certain.balance(place, spec.unit, day)) + uncertain.balance(place, spec.unit, day);
        *balance = places.iter().fold(Paths::ZERO, |total, &place| total + on(place));
    });
    Outlook { frontier: spec.frontier, balances, history_months: history.months }
}

/// The books' flows as the forecast reads them, the same on every path.
///
/// Money tied to an envelope is moved to the envelope itself where it sits: a deposit into savings `for car-fund`
/// arrives at `car-fund`, and the brake job the envelope pays leaves from it. The envelope is no place of money in
/// hand, so what is held for it falls out of every balance asked about, on every path, with no second account kept.
fn moved(flows: &Flows<Qty>, sits: impl Fn(Place) -> Option<Place>) -> Flows<Qty> {
    let held = |end: Place, tie: Place| if tie != Place::NONE && sits(tie) == Some(end) { tie } else { end };
    let mut moved = flows.clone();
    for i in (0..flows.len()).filter(|&i| flows.tie[i] != Place::NONE) {
        moved.from[i] = held(flows.from[i], flows.tie[i]);
        moved.to[i] = held(flows.to[i], flows.tie[i]);
    }
    moved
}

impl Outlook {
    pub fn history_months(&self) -> usize {
        self.history_months
    }

    /// The last day forecast.
    fn horizon(&self) -> Day {
        self.frontier.add_days(self.balances.len() as i32 - 1)
    }

    /// The balances of `from ..= until`, which lie within the forecast.
    fn days(&self, from: Day, until: Day) -> &[Paths] {
        &self.balances[from.days_since(self.frontier) as usize..=until.days_since(self.frontier) as usize]
    }

    /// Month by month after the frontier: the first is what is left of the frontier's month, and the last ends at the
    /// horizon.
    pub fn months(&self) -> Vec<Month> {
        let mut months = Vec::new();
        let mut from = self.frontier.add_days(1);
        while from <= self.horizon() {
            let end = from.month_end().min(self.horizon());
            let days = self.days(from, end);
            let ending = days[days.len() - 1];
            months.push(Month {
                end,
                p10: ending.quantile(LOW),
                p50: ending.quantile(MIDDLE),
                p90: ending.quantile(HIGH),
                overdrawn: overdrawn(days).count_ones(),
            });
            from = end.add_days(1);
        }
        months
    }

    /// The paths that go below zero at any time, if any do.
    pub fn overdraft(&self) -> Option<Overdraft> {
        let first = self.balances.iter().position(|balance| balance.le_mask(SHORT) != 0)?;
        Some(Overdraft { paths: overdrawn(&self.balances).count_ones(), first: self.frontier.add_days(first as i32) })
    }

    /// What can be spent today and leave nine paths in ten at or above zero on every day to the horizon. A path could
    /// spend today what its lowest balance from now on is, and no more; so each path's lowest balance is its slack,
    /// and the tenth percentile of the slacks is what nine paths in ten could all spend. (The tenth percentile of each
    /// day's balances, at its lowest, would be weaker: a different tenth of the paths may be short on each day.)
    pub fn safe_to_spend(&self) -> Option<Safe> {
        let mut slack = *self.balances.first()?;
        let mut tightest = [0usize; PATHS];
        for (day, balance) in self.balances.iter().enumerate() {
            for ((low, when), &now) in slack.0.iter_mut().zip(&mut tightest).zip(&balance.0) {
                if now < *low {
                    (*low, *when) = (now, day);
                }
            }
        }
        let amount = slack.quantile(LOW);
        let path = (0..PATHS).filter(|&p| slack.0[p] == amount.0).min_by_key(|&p| tightest[p]).expect("the quantile is one of the paths' slacks");
        Some(Safe { amount, lowest: self.frontier.add_days(tightest[path] as i32) })
    }
}

/// The paths below zero on at least one of `days`: one bit a path.
fn overdrawn(days: &[Paths]) -> u64 {
    days.iter().fold(0, |mask, balance| mask | balance.le_mask(SHORT))
}

/// A kind of flow: a top-level purpose moving out of one place. Each is resampled on its own, as v5 resampled each
/// category, so one kind having a dear month does not make every kind have one.
struct Stream {
    category: Purpose,
    from: Place,
    /// The party it was last paid to, and the line it was last seen on: the rows made from the stream carry both.
    to: Place,
    source: u32,
    /// What was spent on each day of the month (day 1 first), for each month of the stretch, oldest first.
    months: Vec<[i64; 31]>,
}

/// Every stream of the last stretch of history, and how many months it spans.
struct History {
    streams: Vec<Stream>,
    months: usize,
}

/// A month on one line: the year's months counted from year 0, so adjacent months differ by one.
fn month_number(day: Day) -> i32 {
    let (year, month, _) = day.ymd();
    year * 12 + month as i32 - 1
}

impl History {
    /// The unplanned actual flows in `spec.unit` over the last full months before the frontier: the frontier's own month
    /// is still going, and months before the first flow would only dilute the rest (v5).
    fn read(flows: &Flows<Qty>, spec: &Spec, unplanned: impl Fn(usize) -> Option<Purpose>) -> History {
        let none = History { streams: Vec::new(), months: 0 };
        let last = spec.frontier.month_start().add_days(-1);
        let spent: Vec<(usize, Purpose)> = flows
            .window(Day::MIN, last)
            .filter(|&i| flows.modality[i] == Modality::Actual && flows.unit[i] == spec.unit)
            .filter_map(|i| unplanned(i).map(|category| (i, category)))
            .collect();
        let Some(&(earliest, _)) = spent.first() else { return none };
        let newest = month_number(last);
        let oldest = month_number(flows.day[earliest]).max(newest - (MAX_HISTORY_MONTHS as i32 - 1));
        let months = (newest - oldest + 1) as usize;
        if months < MIN_HISTORY_MONTHS {
            return none;
        }
        let mut streams: Vec<Stream> = Vec::new();
        for (i, category) in spent {
            let Ok(month) = usize::try_from(month_number(flows.day[i]) - oldest) else { continue };
            let found = streams.iter().position(|s| s.category == category && s.from == flows.from[i]);
            let stream = match found {
                Some(s) => &mut streams[s],
                None => {
                    streams.push(Stream { category, from: flows.from[i], to: flows.to[i], source: 0, months: vec![[0; 31]; months] });
                    streams.last_mut().expect("a stream was just pushed")
                }
            };
            (stream.to, stream.source) = (flows.to[i], flows.source[i]);
            stream.months[month][flows.day[i].ymd().2 as usize - 1] += flows.amount[i].0;
        }
        History { streams, months }
    }

    /// The flows on each day after the frontier through the horizon, as planned flows between the places they came
    /// from. Every coming month draws a month of history for every stream, on every path: a path repeats that month,
    /// day for day. A month with fewer days than the one drawn takes the rest on its last day, so nothing is lost.
    ///
    /// A month of a stream is a block of [`PATHS`] draws, numbered in the order the months and streams come, so each
    /// block is its own piece of work and the blocks are drawn on every core at once.
    fn expected(&self, spec: &Spec, rng: &SplitMix) -> Vec<Row<Paths>> {
        let mut months = Vec::new();
        let mut start = spec.frontier.month_start();
        while start <= spec.horizon {
            months.push(start);
            start = start.month_end().add_days(1);
        }
        let blocks: Vec<(u64, Day, &Stream)> = months
            .iter()
            .flat_map(|&start| self.streams.iter().map(move |stream| (start, stream)))
            .enumerate()
            .map(|(block, (start, stream))| (block as u64, start, stream))
            .collect();
        par::map(&blocks, |&(block, start, stream)| self.month(stream, start, block, spec, rng)).into_iter().flatten().collect()
    }

    /// What `stream` takes on each day of the month beginning `start`, on every path, drawn with block `block`.
    fn month(&self, stream: &Stream, start: Day, block: u64, spec: &Spec, rng: &SplitMix) -> Vec<Row<Paths>> {
        let length = start.month_end().days_since(start) as usize + 1;
        let drawn: [usize; PATHS] = std::array::from_fn(|path| rng.below(block * PATHS as u64 + path as u64, self.months));
        let mut rows = Vec::new();
        for day_of_month in 1..=length {
            let day = start.add_days(day_of_month as i32 - 1);
            if day <= spec.frontier || day > spec.horizon {
                continue;
            }
            let through = if day_of_month == length { 31 } else { day_of_month };
            let amount = Lanes(std::array::from_fn(|path| stream.months[drawn[path]][day_of_month - 1..through].iter().sum()));
            if amount != Paths::ZERO {
                rows.push(Row {
                    day,
                    from: stream.from,
                    to: stream.to,
                    unit: spec.unit,
                    purpose: stream.category,
                    modality: Modality::Planned,
                    amount,
                    tie: Place::NONE,
                    source: stream.source,
                });
            }
        }
        rows
    }
}

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// SplitMix64: a counter through a mixing function. It is small and fast and passes the usual statistical tests, and
/// it keeps no state but the seed, which is all a forecast needs from chance. The `k`th number is the mix of the seed
/// advanced `k + 1` steps, so it can be had without the ones before it: whoever draws number `k` gets the same.
struct SplitMix(u64);

fn mix(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl SplitMix {
    /// Seeded from the actual flows, and from nothing else: the same books always draw the same futures, and planning
    /// something new leaves the chances as they were, so two forecasts differ by the plan and not by the dice. A flow's
    /// places and unit are read by their names' words, not their numbers, which a system's declarations move.
    ///
    /// Each flow's words are mixed into what the flows before it left, so this is a chain: it is walked in order, on one
    /// thread, as the one step here that the definition of the seed does not let go of its order.
    fn seeded(flows: &Flows<Qty>, names: Names<'_>) -> SplitMix {
        let place = |p: Place| names.places[p.0 as usize];
        let seed = (0..flows.len()).filter(|&i| flows.modality[i] == Modality::Actual).fold(0u64, |seed, i| {
            let words = [flows.day[i].0 as u64, place(flows.from[i]), place(flows.to[i]), names.units[flows.unit[i].0 as usize], flows.amount[i].0 as u64];
            words.iter().fold(seed, |seed, &word| mix(seed.wrapping_add(GOLDEN) ^ word))
        });
        SplitMix(seed)
    }

    /// The `k`th number of the stream, counting from zero.
    fn draw(&self, k: u64) -> u64 {
        mix(self.0.wrapping_add(GOLDEN.wrapping_mul(k.wrapping_add(1))))
    }

    /// The `k`th draw as a number uniform in `0..n`: the high half of a 128-bit product, which needs no division and is
    /// biased by under 2⁻⁶⁴·n.
    fn below(&self, k: u64, n: usize) -> usize {
        ((self.draw(k) as u128 * n as u128) >> 64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTSIDE: Place = Place(0);
    const CHECKING: Place = Place(1);
    const BAKERY: Place = Place(2);
    const USD: Unit = Unit(0);
    const FOOD: Purpose = Purpose(1);
    const TRIP: Purpose = Purpose(2);

    fn day(s: &str) -> Day {
        Day::parse(s.as_bytes()).unwrap()
    }

    fn row(d: &str, from: Place, to: Place, amount: i64, purpose: Purpose, modality: Modality) -> Row<Qty> {
        Row { day: day(d), from, to, unit: USD, purpose, modality, amount: Qty(amount), tie: Place::NONE, source: 0 }
    }

    /// 1,000.00 in checking in January, and what was spent at the bakery on the 10th of January through April.
    fn books(spent: [i64; 4]) -> Vec<Row<Qty>> {
        let mut rows = vec![row("2026-01-01", OUTSIDE, CHECKING, 100_000, Purpose(0), Modality::Actual)];
        for (when, amount) in ["2026-01-10", "2026-02-10", "2026-03-10", "2026-04-10"].into_iter().zip(spent) {
            rows.push(row(when, CHECKING, BAKERY, amount, FOOD, Modality::Actual));
        }
        rows
    }

    const MIXED: [i64; 4] = [1_000, 5_000, 12_000, 3_000];

    /// The words of these books' places and units are their numbers: the names a book would give them are not needed.
    const NUMBERED: Names<'static> = Names { places: &[0, 1, 2, 3, 4, 5, 6, 7], units: &[0, 1] };

    fn spec(horizon: &str) -> Spec<'static> {
        Spec { frontier: day("2026-05-15"), horizon: day(horizon), unit: USD, names: NUMBERED }
    }

    fn bakery_spending(flows: &Flows<Qty>) -> impl Fn(usize) -> Option<Purpose> + '_ {
        |i| (flows.to[i] == BAKERY).then_some(flows.purpose[i])
    }

    fn outlook(rows: Vec<Row<Qty>>, horizon: &str) -> Outlook {
        let flows = Flows::new(rows);
        forecast(&flows, spec(horizon), |place| place == CHECKING, bakery_spending(&flows), |_| None)
    }

    #[test]
    fn the_same_books_give_the_same_futures() {
        let first = outlook(books(MIXED), "2026-09-30");
        let again = outlook(books(MIXED), "2026-09-30");
        assert_eq!(first.months(), again.months());
        assert_eq!(first.history_months(), 4);
        let september = first.months()[4];
        assert_eq!(september, Month { end: day("2026-09-30"), p10: Qty(47_000), p50: Qty(58_000), p90: Qty(67_000), overdrawn: 0 });
        let longer = outlook(books(MIXED), "2026-12-31");
        assert_eq!(longer.months()[..5], first.months()[..], "a longer horizon leaves the nearer months as they were");
    }

    #[test]
    fn what_is_planned_is_the_same_on_every_path_and_spending_is_not() {
        let mut rows = books(MIXED);
        rows.push(row("2026-06-14", CHECKING, BAKERY, 30_000, TRIP, Modality::Planned));
        let flows = Flows::new(rows);
        let history = History::read(&flows, &spec("2026-07-31"), bakery_spending(&flows));
        let drawn = history.expected(&spec("2026-07-31"), &SplitMix::seeded(&flows, NUMBERED));
        assert!(!drawn.is_empty() && drawn.iter().all(|row| row.purpose == FOOD && row.modality == Modality::Planned));
        assert!(drawn.iter().any(|row| row.amount.known().is_none()), "the paths draw different months");
        let certain = moved(&flows, |_| None);
        let kept = (0..certain.len()).filter(|&i| Admit::FORECAST.admits(certain.modality[i])).count();
        assert_eq!(kept, 6, "the opening, four months of spending and the plan, each one exact amount whatever the path");
    }

    #[test]
    fn a_draw_is_the_same_whoever_takes_it_and_whenever() {
        let flows = Flows::new(books(MIXED));
        let rng = SplitMix::seeded(&flows, NUMBERED);
        // The draws are the numbers a generator stepping a counter returns one after another.
        let mut counter = rng.0;
        for k in 0..1_000 {
            counter = counter.wrapping_add(GOLDEN);
            assert_eq!(rng.draw(k), mix(counter));
        }
        // And the futures are those of every block drawn in order, however the blocks are shared among workers.
        let history = History::read(&flows, &spec("2026-12-31"), bakery_spending(&flows));
        assert_eq!(history.streams.len(), 1);
        let all = history.expected(&spec("2026-12-31"), &rng);
        let months = ["2026-05-01", "2026-06-01", "2026-07-01", "2026-08-01", "2026-09-01", "2026-10-01", "2026-11-01", "2026-12-01"];
        let by_hand: Vec<Row<Paths>> =
            months.into_iter().enumerate().flat_map(|(block, start)| history.month(&history.streams[0], day(start), block as u64, &spec("2026-12-31"), &rng)).collect();
        assert_eq!(all.len(), by_hand.len());
        assert!(all.iter().zip(&by_hand).all(|(a, b)| (a.day, a.amount) == (b.day, b.amount)));
    }

    #[test]
    fn spending_that_never_varies_leaves_the_paths_in_agreement() {
        let outlook = outlook(books([4_000; 4]), "2026-07-31");
        for month in outlook.months() {
            assert!(month.p10 == month.p50 && month.p50 == month.p90, "{month:?}");
        }
        // Four months at 40.00 are spent by the frontier, and June and July each spend 40.00 more (May's 10th is past).
        assert_eq!(outlook.months()[2].p50, Qty(100_000 - 6 * 4_000));
    }

    #[test]
    fn a_planned_trip_that_overdraws_shows_in_the_month_it_falls() {
        let mut rows = books(MIXED);
        rows.truncate(1);
        rows.push(row("2026-06-14", CHECKING, BAKERY, 150_000, FOOD, Modality::Planned));
        let outlook = outlook(rows, "2026-08-31");
        assert_eq!(outlook.history_months(), 0, "too little spending to draw from, so the paths agree");
        assert_eq!(outlook.months().iter().map(|m| m.overdrawn).collect::<Vec<_>>(), [0, 64, 64, 64]);
        assert_eq!(outlook.overdraft(), Some(Overdraft { paths: 64, first: day("2026-06-14") }));
        assert_eq!(outlook.safe_to_spend(), Some(Safe { amount: Qty(-50_000), lowest: day("2026-06-14") }));
    }
}
