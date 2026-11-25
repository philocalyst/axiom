//! The book the benchmark reads: a household and its small business, year after year, written in the language's own text.
//!
//! Everything is drawn from one SplitMix64 stream with a fixed seed and nothing reads a clock, so the same arguments
//! give the same text, byte for byte, on every machine. The generator keeps the balances of the accounts as it writes
//! (the money is whole cents), so every monthly statement it writes is true and the book reads without a mismatch.

use axiom_core::Day;

/// The seed of the stream every draw comes from.
const SEED: u64 = 0xA710_0000_5EED_0001;

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// A counter through a mixing function: all the chance the generator needs.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GOLDEN);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n`: the high half of a 128-bit product.
    fn below(&mut self, n: u64) -> u64 {
        ((self.next() as u128 * n as u128) >> 64) as u64
    }
}

/// Parties of the household: the kinds they are of, and how many of each are drawn from.
const SHOPS: [&str; 9] = ["grocer", "utility", "store", "streaming", "gym", "merchant", "insurer", "phone-company", "org"];
const TRADES: [&str; 2] = ["software", "contractor"];
const SHOP_PARTIES: u64 = 228;
const TRADE_PARTIES: u64 = 60;
const CLIENTS: u64 = 12;

/// Household purposes under the ones the standard library declares, and the business purposes the project's laws watch.
const PARENTS: [&str; 8] = ["food", "home", "fun", "transport", "utilities", "insurance", "travel", "repair"];
const HOUSEHOLD_PURPOSES: u64 = 30;
const BUSINESS_PURPOSES: [&str; 7] = ["biz-1", "biz-2", "biz-3", "business-meal", "home-office-cost", "marketing", "expense-watch"];

const SECURITIES: usize = 30;
const BROKERS: [&str; 3] = ["fidelity", "schwab", "etrade"];

/// The cards and accounts a purchase is made with, in the order they are drawn from: checking, the two cards, and the
/// business account.
const PAYERS: [&str; 4] = ["checking", "visa", "amex", "business"];

/// Money is whole cents.
const DOLLAR: i64 = 100;

/// Opening balances, dated the day before the books begin.
const OPENING_CHECKING: i64 = 3_000_000 * DOLLAR;
const OPENING_SAVINGS: i64 = 500_000 * DOLLAR;
const OPENING_BUSINESS: i64 = 50_000 * DOLLAR;

const PAYCHECK_NET: i64 = 20_205 * DOLLAR;
const RENT: i64 = 2_850 * DOLLAR;
const CAR_PAYMENT: i64 = 450 * DOLLAR;
const TRANSFER: i64 = 10_000 * DOLLAR;

/// What the book is made of.
pub struct Shape {
    /// How many calendar years, from 2006 on.
    pub years: i32,
}

/// The files of the book: `(path, text)`.
pub fn book(shape: &Shape) -> Vec<(String, String)> {
    let first = Day::from_ymd(2006, 1, 1).expect("a day of the calendar");
    let last = Day::from_ymd(2005 + shape.years, 12, 31).expect("a day of the calendar");
    let mut files = vec![("axiom.ax".to_owned(), household()), ("accounts.ax".to_owned(), parties()), ("tax.ax".to_owned(), laws())];
    files.extend(Journal::new().write(first, last));
    files
}

fn household() -> String {
    "base USD\n\nuse std\nuse us\nuse us/securities\nuse us/401k\n\n\
     entity me : person\n  born   1985-03-14\n  filing single\n  lives  us\n  \
     checking : deposit\n  savings : deposit\n  business : deposit\n  visa : credit-card\n  amex : credit-card\n  \
     retirement : 401k\n    employer acme\n  \
     fidelity : brokerage\n    select hifo\n  schwab : brokerage\n    select fifo\n  etrade : brokerage\n    select hifo\n"
        .to_owned()
}

/// The parties, the purposes and the contracts.
fn parties() -> String {
    let mut text = String::from("kind dividend-payer : org\n  pays dividend\nkind interest-payer : org\n  pays interest\n\n");
    for p in 0..HOUSEHOLD_PURPOSES {
        text += &format!("purpose cat-{p:02} : {}\n", PARENTS[p as usize % PARENTS.len()]);
    }
    text += "purpose payroll-tax : tax-paid\npurpose design\npurpose business-expense\n";
    for purpose in BUSINESS_PURPOSES {
        text += &format!("purpose {purpose} : business-expense\n");
    }
    for s in 0..SECURITIES {
        text += &format!("commodity S{s:02} : {}\n  precision 4\n", if s % 3 == 0 { "fund" } else { "stock" });
    }
    text += "\nentity acme : employer\nentity landlord : landlord\nentity lender-co : lender\nentity payroll-office #payroll-tax\n";
    text += "entity bank-co : interest-payer\nentity dividend-source : dividend-payer\n";
    for v in 0..SHOP_PARTIES {
        text += &format!("entity vendor-{v:03} : {} #cat-{:02}\n", SHOPS[v as usize % SHOPS.len()], v % HOUSEHOLD_PURPOSES);
    }
    for v in 0..TRADE_PARTIES {
        let at = SHOP_PARTIES + v;
        text += &format!("entity vendor-{at:03} : {} #{}\n", TRADES[v as usize % TRADES.len()], BUSINESS_PURPOSES[v as usize % BUSINESS_PURPOSES.len()]);
    }
    for c in 0..CLIENTS {
        text += &format!("entity client-{c:02} : client #design\n");
    }
    text += "\n/// The rent, kept on the first of every month.\ncontract apartment-rent with landlord\n  2_850 USD monthly on 1 from checking\n  from 2006-01-01\n";
    text += "\n/// The car, paid off on the fifth.\ncontract car-payment with lender-co\n  450 USD monthly on 5 from checking #transport\n  from 2006-01-01\n";
    text += "\n/// The paycheck is gross; the 401(k) takes its deferral and the rest is withheld.\ncontract paycheck with acme\n  30_000 USD monthly on 15 into me\n  from 2006-01-15\n";
    text += "  -> retirement 1_500 USD #pre-tax-deferral\n  -> irs 6_000 USD\n  -> payroll-office 2_295 USD\n  -> checking ...\n";
    text
}

/// The project's own laws: the business's receipts and expenses, a cap on one kind of spending, a tally of what each
/// household purpose took, and two watches that read what the laws before them counted.
fn laws() -> String {
    let mut text = String::from(
        "law cash-receipts\n  on flow\n  when purpose is #design\n  count amount as gross-receipts\n\n\
         law deductible-expense\n  on flow\n  when purpose is #business-expense\n  count amount as business-expenses\n\n\
         law half-deductible\n  on flow\n  when purpose is #business-meal\n  count amount * 50% as business-expenses\n\n\
         law home-office\n  on flow\n  when purpose is #home-office-cost\n  count amount * 30% as business-expenses\n\n\
         law marketing-cap\n  on flow\n  when purpose is #marketing\n  count amount as marketing-spend\n  \
         require value(tally(marketing-spend), USD) <= 150_000 USD \"marketing over the yearly budget\"\n\n\
         law expense-watch\n  on flow\n  when purpose is #expense-watch\n  \
         require value(tally(business-expenses), USD) <= 90_000 USD \"business expenses over the plan\"\n\n",
    );
    for parent in PARENTS {
        text += &format!("law track-{parent}\n  on flow\n  when purpose is #{parent}\n  count amount as {parent}-spend\n\n");
    }
    text += "law grocery-watch\n  on flow\n  when purpose is #groceries\n  require value(tally(food-spend), USD) <= 60_000 USD \"groceries over the yearly plan\"\n";
    text
}

/// Whole cents as the language writes an amount.
fn usd(cents: i64) -> String {
    format!("{}.{:02} USD", cents / 100, cents % 100)
}

/// What the accounts and holdings are as the days go by.
struct Journal {
    rng: Rng,
    checking: i64,
    savings: i64,
    business: i64,
    /// What each card is owed, in cents.
    owed: [i64; 2],
    price: [i64; SECURITIES],
    held: [[u64; SECURITIES]; BROKERS.len()],
}

impl Journal {
    fn new() -> Journal {
        let mut rng = Rng(SEED);
        let price = std::array::from_fn(|_| 2_000 + rng.below(8_000) as i64);
        Journal { rng, checking: OPENING_CHECKING, savings: OPENING_SAVINGS, business: OPENING_BUSINESS, owed: [0; 2], price, held: [[0; SECURITIES]; BROKERS.len()] }
    }

    /// A month file for every month from `first` through `last`, and the prices of the securities, week by week.
    fn write(mut self, first: Day, last: Day) -> Vec<(String, String)> {
        let mut files = Vec::new();
        let mut prices = String::new();
        let mut month = format!("opening 2005-12-31\n  checking {}\n  savings {}\n  business {}\n\n", usd(self.checking), usd(self.savings), usd(self.business));
        let mut day = first;
        while day <= last {
            self.day(day, &mut month, &mut prices);
            if day == day.month_end() {
                let (year, m, _) = day.ymd();
                files.push((format!("journal/{year}/{m:02}.ax"), std::mem::take(&mut month)));
            }
            day = day.add_days(1);
        }
        files.push(("prices/weekly.ax".to_owned(), prices));
        files
    }

    fn day(&mut self, day: Day, out: &mut String, prices: &mut String) {
        let (_, _, of_month) = day.ymd();
        if of_month == 1 {
            self.checking -= RENT;
            *out += &format!("{day} apartment-rent\n");
        }
        if of_month == 5 {
            self.checking -= CAR_PAYMENT;
            *out += &format!("{day} car-payment\n");
        }
        if of_month == 15 {
            self.checking += PAYCHECK_NET;
            *out += &format!("{day} paycheck\n");
            for _ in 0..3 {
                let client = self.rng.below(CLIENTS);
                let fee = 200_000 + self.rng.below(600_000) as i64;
                self.business += fee;
                *out += &format!("{day} business <- client-{client:02} {} #design\n", usd(fee));
            }
        }
        if of_month == 26 {
            self.business -= TRANSFER;
            self.checking += TRANSFER;
            *out += &format!("{day} business -> checking {} #transfer\n", usd(TRANSFER));
        }
        if of_month == 27 {
            for (card, name) in ["visa", "amex"].into_iter().enumerate() {
                let owed = std::mem::take(&mut self.owed[card]);
                if owed > 0 {
                    self.checking -= owed;
                    *out += &format!("{day} checking -> {name} {}\n", usd(owed));
                }
            }
        }
        if day.0 % 7 == 0 {
            self.market(day, out, prices);
        }
        for _ in 0..62 + self.rng.below(10) {
            self.purchase(day, out);
        }
        if day == day.month_end() {
            self.close_month(day, out);
        }
    }

    /// One thing bought with a card or an account, from a party drawn without much care for fairness: the low numbers are
    /// the regulars.
    fn purchase(&mut self, day: Day, out: &mut String) {
        let payer = match self.rng.below(20) {
            0..=4 => 0,
            5..=11 => 1,
            12..=16 => 2,
            _ => 3,
        };
        let amount = 100 + self.rng.below(1_600) as i64;
        let party = if payer == 3 {
            SHOP_PARTIES + self.rng.below(TRADE_PARTIES)
        } else {
            self.rng.below(SHOP_PARTIES).min(self.rng.below(SHOP_PARTIES))
        };
        match payer {
            0 => self.checking -= amount,
            1 | 2 => self.owed[payer - 1] += amount,
            _ => self.business -= amount,
        }
        *out += &format!("{day} {} -> vendor-{party:03} {}\n", PAYERS[payer], usd(amount));
    }

    /// The weekly prices, two buys and most weeks a sale, in the brokerages' lots.
    fn market(&mut self, day: Day, out: &mut String, prices: &mut String) {
        for (s, price) in self.price.iter_mut().enumerate() {
            let drift = self.rng.below(1_000) as i64 - 480;
            *price = (*price * (10_000 + drift) / 10_000).max(100);
            *prices += &format!("{day} S{s:02} = {}\n", usd(*price));
        }
        for _ in 0..2 {
            let (broker, security) = (self.rng.below(BROKERS.len() as u64) as usize, self.rng.below(SECURITIES as u64) as usize);
            let shares = 1 + self.rng.below(20);
            let price = self.price[security];
            self.checking -= shares as i64 * price;
            self.held[broker][security] += shares;
            *out += &format!("{day} checking -> {} {shares} S{security:02} @ {}\n", BROKERS[broker], usd(price));
        }
        if self.rng.below(10) < 6 {
            for _ in 0..5 {
                let (broker, security) = (self.rng.below(BROKERS.len() as u64) as usize, self.rng.below(SECURITIES as u64) as usize);
                let held = self.held[broker][security];
                if held == 0 {
                    continue;
                }
                let shares = 1 + self.rng.below(held);
                let price = self.price[security];
                self.checking += shares as i64 * price;
                self.held[broker][security] -= shares;
                *out += &format!("{day} {} {shares} S{security:02} -> checking @ {}\n", BROKERS[broker], usd(price));
                break;
            }
        }
    }

    /// Interest, a dividend each quarter, and the statements that say what each account holds.
    fn close_month(&mut self, day: Day, out: &mut String) {
        let interest = 1_000 + self.rng.below(5_000) as i64;
        self.savings += interest;
        *out += &format!("{day} savings <- bank-co {} #interest\n", usd(interest));
        if day.ymd().1.is_multiple_of(3) {
            for broker in BROKERS {
                *out += &format!("{day} {broker} <- dividend-source {}\n", usd(5_000 + self.rng.below(20_000) as i64));
            }
        }
        // Dividends are not tracked in the checking balance: they land in the brokerages.
        *out += &format!("{day} checking = {}\n{day} savings = {}\n{day} business = {}\n", usd(self.checking), usd(self.savings), usd(self.business));
        *out += &format!("{day} visa = {}\n{day} amex = {}\n", usd(self.owed[0]), usd(self.owed[1]));
    }
}
