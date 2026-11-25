//! The income tax returns of the western states, worked by hand from the figures each system cites: a resident whose only
//! income is wages from an employer, a withholding to the state's authority, and the return that follows for the years
//! 2024, 2025 and 2026, single and joint, at a low income and a high one. The expected values come from the cited
//! schedules applied slice by slice (each rounded half to even to the cent), the tax then rounded to the whole dollar as
//! the return is, and for Colorado, Hawaii, California and Oregon read from the printed tax table: the schedule at the middle
//! of the step the taxable income falls in (for Oregon each bracket's slice rounded to the dollar), not from the systems.

use axiom_testkit::*;

/// The state's authority, and the tally of its taxable income and of its tax (what is owed before payments).
fn authority(state: &str) -> &'static str {
    match state {
        "az" => "az-dor",
        "ca" => "ftb",
        "co" => "co-dor",
        "hi" => "hi-dotax",
        "id" => "id-tax-commission",
        "mt" => "mt-dor",
        "nm" => "nm-trd",
        "or" => "or-dor",
        "ut" => "ut-tax-commission",
        "wa" => "wa-dor",
        _ => unreachable!(),
    }
}

/// A resident of `state` who files as `filing`, with `children` to claim, paid `wages` on February 1 of `year` with
/// `withheld` of it sent to the state.
fn resident(state: &str, filing: &str, children: u32, year: i32, wages: &str, withheld: &str) -> axiom_model::Book {
    let root = with_kids(format!("base USD\nuse std\nuse us\nuse us/{state}\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/{state}\n  checking : deposit\n\nentity acme : employer\n"), "me", children);
    let stub = format!("{year}-02-01 me <- acme {wages} USD\n  -> {} {withheld} USD\n  -> checking ...\n", authority(state));
    inline(&[("book.ax", &root), ("journal.ax", &stub)])
}

/// (state, year, filing, children, wages, withheld, taxable income, tax, owed or, if negative, refunded). The owed is the
/// tax less what was withheld, before the refundable credits that `credits` gives.
type Return = (&'static str, i32, &'static str, u32, &'static str, &'static str, &'static str, &'static str, &'static str);
const RETURNS: &[Return] = &[
    ("az", 2024, "single", 0, "30000", "800", "15400.00", "385.00", "-415.00"),
    ("co", 2024, "single", 0, "30000", "800", "15400.00", "652.00", "-148.00"),
    ("id", 2024, "single", 0, "30000", "800", "15400.00", "611.00", "-189.00"),
    ("hi", 2024, "single", 0, "30000", "800", "24456.00", "1390.00", "590.00"),
    ("mt", 2024, "single", 0, "30000", "800", "15400.00", "724.00", "-76.00"),
    ("nm", 2024, "single", 0, "30000", "800", "14400.00", "429.00", "-371.00"),
    ("or", 2024, "single", 0, "30000", "800", "25639.00", "1694.00", "894.00"),
    ("ut", 2024, "single", 0, "30000", "800", "30000.00", "650.00", "-150.00"),
    ("az", 2024, "single", 0, "180000", "9000", "165400.00", "4135.00", "-4865.00"),
    ("co", 2024, "single", 0, "180000", "9000", "165400.00", "7030.00", "-1970.00"),
    ("id", 2024, "single", 0, "180000", "9000", "165400.00", "9153.00", "153.00"),
    ("hi", 2024, "single", 0, "180000", "9000", "174456.00", "13830.00", "4830.00"),
    ("mt", 2024, "single", 0, "180000", "9000", "165400.00", "9513.00", "513.00"),
    ("nm", 2024, "single", 0, "180000", "9000", "165400.00", "7825.00", "-1175.00"),
    ("or", 2024, "single", 0, "180000", "9000", "177255.00", "15809.00", "6809.00"),
    ("ut", 2024, "single", 0, "180000", "9000", "180000.00", "8190.00", "-810.00"),
    ("az", 2024, "joint", 2, "60000", "1500", "30800.00", "570.00", "-930.00"),
    ("co", 2024, "joint", 2, "60000", "1500", "30800.00", "1307.00", "-193.00"),
    ("id", 2024, "joint", 2, "60000", "1500", "30800.00", "812.00", "-688.00"),
    ("hi", 2024, "joint", 2, "60000", "1500", "46624.00", "2608.00", "1108.00"),
    ("mt", 2024, "joint", 2, "60000", "1500", "30800.00", "1448.00", "-52.00"),
    ("nm", 2024, "joint", 2, "60000", "1500", "26800.00", "905.00", "-595.00"),
    ("or", 2024, "joint", 2, "60000", "1500", "54505.00", "3172.00", "1672.00"),
    ("ut", 2024, "joint", 2, "60000", "1500", "60000.00", "941.00", "-559.00"),
    ("az", 2024, "joint", 2, "360000", "9000", "330800.00", "8070.00", "-930.00"),
    ("co", 2024, "joint", 2, "360000", "9000", "344000.00", "14620.00", "5620.00"),
    ("id", 2024, "joint", 2, "360000", "9000", "330800.00", "17897.00", "8897.00"),
    ("hi", 2024, "joint", 2, "360000", "9000", "346624.00", "27453.00", "18453.00"),
    ("mt", 2024, "joint", 2, "360000", "9000", "330800.00", "19025.00", "10025.00"),
    ("nm", 2024, "joint", 2, "360000", "9000", "326800.00", "15723.00", "6723.00"),
    ("or", 2024, "joint", 2, "360000", "9000", "354505.00", "31620.00", "22620.00"),
    ("ut", 2024, "joint", 2, "360000", "9000", "360000.00", "16380.00", "7380.00"),
    ("az", 2024, "single", 1, "30000", "800", "15400.00", "285.00", "-515.00"),
    ("co", 2024, "single", 1, "30000", "800", "15400.00", "652.00", "-148.00"),
    ("id", 2024, "single", 1, "30000", "800", "15400.00", "406.00", "-394.00"),
    ("hi", 2024, "single", 1, "30000", "800", "23312.00", "1305.00", "505.00"),
    ("mt", 2024, "single", 1, "30000", "800", "15400.00", "724.00", "-76.00"),
    ("nm", 2024, "single", 1, "30000", "800", "13400.00", "382.00", "-418.00"),
    ("or", 2024, "single", 1, "30000", "800", "27255.00", "1585.00", "785.00"),
    ("ut", 2024, "single", 1, "30000", "800", "30000.00", "none", "-800.00"),
    ("az", 2025, "single", 0, "30000", "800", "14250.00", "356.00", "-444.00"),
    ("co", 2025, "single", 0, "30000", "800", "14250.00", "627.00", "-173.00"),
    ("id", 2025, "single", 0, "30000", "800", "14250.00", "500.00", "-300.00"),
    ("hi", 2025, "single", 0, "30000", "800", "24456.00", "892.00", "92.00"),
    ("mt", 2025, "single", 0, "30000", "800", "14250.00", "670.00", "-130.00"),
    ("nm", 2025, "single", 0, "30000", "800", "13250.00", "331.00", "-469.00"),
    ("or", 2025, "single", 0, "30000", "800", "25693.50", "1678.00", "878.00"),
    ("ut", 2025, "single", 0, "30000", "800", "30000.00", "558.00", "-242.00"),
    ("az", 2025, "single", 0, "180000", "9000", "164250.00", "4106.00", "-4894.00"),
    ("co", 2025, "single", 0, "180000", "9000", "164250.00", "7227.00", "-1773.00"),
    ("id", 2025, "single", 0, "180000", "9000", "164250.00", "8450.00", "-550.00"),
    ("hi", 2025, "single", 0, "180000", "9000", "174456.00", "12298.00", "3298.00"),
    ("mt", 2025, "single", 0, "180000", "9000", "164250.00", "9438.00", "438.00"),
    ("nm", 2025, "single", 0, "180000", "9000", "164250.00", "7506.00", "-1494.00"),
    ("or", 2025, "single", 0, "180000", "9000", "177165.00", "15791.00", "6791.00"),
    ("ut", 2025, "single", 0, "180000", "9000", "180000.00", "8100.00", "-900.00"),
    ("az", 2025, "joint", 2, "60000", "1500", "28500.00", "513.00", "-987.00"),
    ("co", 2025, "joint", 2, "60000", "1500", "28500.00", "1252.00", "-248.00"),
    ("id", 2025, "joint", 2, "60000", "1500", "28500.00", "591.00", "-909.00"),
    ("hi", 2025, "joint", 2, "60000", "1500", "46624.00", "1630.00", "130.00"),
    ("mt", 2025, "joint", 2, "60000", "1500", "28500.00", "1340.00", "-160.00"),
    ("nm", 2025, "joint", 2, "60000", "1500", "24500.00", "648.00", "-852.00"),
    ("or", 2025, "joint", 2, "60000", "1500", "54330.00", "3110.00", "1610.00"),
    ("ut", 2025, "joint", 2, "60000", "1500", "60000.00", "677.00", "-823.00"),
    ("az", 2025, "joint", 2, "360000", "9000", "328500.00", "8013.00", "-987.00"),
    ("co", 2025, "joint", 2, "360000", "9000", "344000.00", "15136.00", "6136.00"),
    ("id", 2025, "joint", 2, "360000", "9000", "328500.00", "16491.00", "7491.00"),
    ("hi", 2025, "joint", 2, "360000", "9000", "346624.00", "24416.00", "15416.00"),
    ("mt", 2025, "joint", 2, "360000", "9000", "328500.00", "18875.00", "9875.00"),
    ("nm", 2025, "joint", 2, "360000", "9000", "324500.00", "15185.00", "6185.00"),
    ("or", 2025, "joint", 2, "360000", "9000", "354330.00", "31585.00", "22585.00"),
    ("ut", 2025, "joint", 2, "360000", "9000", "360000.00", "16200.00", "7200.00"),
    ("az", 2025, "single", 1, "30000", "800", "14250.00", "256.00", "-544.00"),
    ("co", 2025, "single", 1, "30000", "800", "14250.00", "627.00", "-173.00"),
    ("id", 2025, "single", 1, "30000", "800", "14250.00", "295.00", "-505.00"),
    ("hi", 2025, "single", 1, "30000", "800", "23312.00", "816.00", "16.00"),
    ("mt", 2025, "single", 1, "30000", "800", "14250.00", "670.00", "-130.00"),
    ("nm", 2025, "single", 1, "30000", "800", "12250.00", "299.00", "-501.00"),
    ("or", 2025, "single", 1, "30000", "800", "27165.00", "1553.00", "753.00"),
    ("ut", 2025, "single", 1, "30000", "800", "30000.00", "none", "-800.00"),
    ("az", 2026, "single", 0, "30000", "800", "14250.00", "356.00", "-444.00"),
    ("co", 2026, "single", 0, "30000", "800", "13900.00", "609.00", "-191.00"),
    ("id", 2026, "single", 0, "30000", "800", "13900.00", "482.00", "-318.00"),
    ("hi", 2026, "single", 0, "30000", "800", "20856.00", "659.00", "-141.00"),
    ("mt", 2026, "single", 0, "30000", "800", "13900.00", "653.00", "-147.00"),
    ("nm", 2026, "single", 0, "30000", "800", "12900.00", "319.00", "-481.00"),
    ("or", 2026, "single", 0, "30000", "800", "25670.00", "1662.00", "862.00"),
    ("ut", 2026, "single", 0, "30000", "800", "30000.00", "516.00", "-284.00"),
    ("az", 2026, "single", 0, "180000", "9000", "164250.00", "4106.00", "-4894.00"),
    ("co", 2026, "single", 0, "180000", "9000", "163900.00", "7212.00", "-1788.00"),
    ("id", 2026, "single", 0, "180000", "9000", "163900.00", "8432.00", "-568.00"),
    ("hi", 2026, "single", 0, "180000", "9000", "170856.00", "12014.00", "3014.00"),
    ("mt", 2026, "single", 0, "180000", "9000", "163900.00", "8809.00", "-191.00"),
    ("nm", 2026, "single", 0, "180000", "9000", "163900.00", "7489.00", "-1511.00"),
    ("or", 2026, "single", 0, "180000", "9000", "177090.00", "15775.00", "6775.00"),
    ("ut", 2026, "single", 0, "180000", "9000", "180000.00", "8010.00", "-990.00"),
    ("az", 2026, "joint", 2, "60000", "1500", "28500.00", "463.00", "-1037.00"),
    ("co", 2026, "joint", 2, "60000", "1500", "27800.00", "1221.00", "-279.00"),
    ("id", 2026, "joint", 2, "60000", "1500", "27800.00", "963.00", "-537.00"),
    ("hi", 2026, "joint", 2, "60000", "1500", "39424.00", "1170.00", "-330.00"),
    ("mt", 2026, "joint", 2, "60000", "1500", "27800.00", "1307.00", "-193.00"),
    ("nm", 2026, "joint", 2, "60000", "1500", "23800.00", "626.00", "-874.00"),
    ("or", 2026, "joint", 2, "60000", "1500", "54180.00", "3051.00", "1551.00"),
    ("ut", 2026, "joint", 2, "60000", "1500", "60000.00", "525.00", "-975.00"),
    ("az", 2026, "joint", 2, "360000", "9000", "328500.00", "7963.00", "-1037.00"),
    ("co", 2026, "joint", 2, "360000", "9000", "358000.00", "15752.00", "6752.00"),
    ("id", 2026, "joint", 2, "360000", "9000", "327800.00", "16863.00", "7863.00"),
    ("hi", 2026, "joint", 2, "360000", "9000", "339424.00", "23847.00", "14847.00"),
    ("mt", 2026, "joint", 2, "360000", "9000", "327800.00", "17618.00", "8618.00"),
    ("nm", 2026, "joint", 2, "360000", "9000", "323800.00", "15143.00", "6143.00"),
    ("or", 2026, "joint", 2, "360000", "9000", "354180.00", "31551.00", "22551.00"),
    ("ut", 2026, "joint", 2, "360000", "9000", "360000.00", "16020.00", "7020.00"),
    ("az", 2026, "single", 1, "30000", "800", "14250.00", "231.00", "-569.00"),
    ("co", 2026, "single", 1, "30000", "800", "13900.00", "609.00", "-191.00"),
    ("id", 2026, "single", 1, "30000", "800", "13900.00", "482.00", "-318.00"),
    ("hi", 2026, "single", 1, "30000", "800", "19712.00", "586.00", "-214.00"),
    ("mt", 2026, "single", 1, "30000", "800", "13900.00", "653.00", "-147.00"),
    ("nm", 2026, "single", 1, "30000", "800", "11900.00", "287.00", "-513.00"),
    ("or", 2026, "single", 1, "30000", "800", "27090.00", "1521.00", "721.00"),
    ("ut", 2026, "single", 1, "30000", "800", "30000.00", "none", "-800.00"),
    ("az", 2024, "separate", 1, "40000", "500", "25400.00", "535.00", "35.00"),
    ("hi", 2024, "separate", 1, "40000", "500", "33312.00", "2062.00", "1562.00"),
    ("az", 2024, "head-of-household", 1, "40000", "500", "18100.00", "353.00", "-147.00"),
    ("hi", 2024, "head-of-household", 1, "40000", "500", "31288.00", "1690.00", "1190.00"),
    ("hi", 2024, "surviving-spouse", 1, "40000", "500", "28912.00", "1372.00", "872.00"),
    ("az", 2025, "separate", 1, "40000", "500", "24250.00", "506.00", "6.00"),
    ("hi", 2025, "separate", 1, "40000", "500", "33312.00", "1493.00", "993.00"),
    ("az", 2025, "head-of-household", 1, "40000", "500", "16375.00", "309.00", "-191.00"),
    ("hi", 2025, "head-of-household", 1, "40000", "500", "31288.00", "986.00", "486.00"),
    ("az", 2025, "surviving-spouse", 1, "40000", "500", "8500.00", "113.00", "-387.00"),
    ("hi", 2025, "surviving-spouse", 1, "40000", "500", "28912.00", "583.00", "83.00"),
    ("az", 2026, "separate", 1, "40000", "500", "24250.00", "481.00", "-19.00"),
    ("hi", 2026, "separate", 1, "40000", "500", "29712.00", "1249.00", "749.00"),
    ("az", 2026, "head-of-household", 1, "40000", "500", "16375.00", "284.00", "-216.00"),
    ("hi", 2026, "head-of-household", 1, "40000", "500", "25712.00", "659.00", "159.00"),
    ("az", 2026, "surviving-spouse", 1, "40000", "500", "8500.00", "88.00", "-412.00"),
    ("hi", 2026, "surviving-spouse", 1, "40000", "500", "21712.00", "350.00", "-150.00"),
];

/// The federal earned income credit of the rows with children and low pay (the Instructions for Form 1040 compute it at the
/// middle of the 50 USD row of the earned income): the credit rate times the earned income amount (rounded), less the
/// phase-out rate times the income in the middle of the row over the start (single, and head of household and surviving
/// spouse; the joint start is higher), rounded. 2 children, joint, 60,000 USD (row 60,000 to 60,050, middle 60,025): 2024
/// 6,960 - 21.06% x (60,025 - 29,640) = 560.8 -> 561; 2025 7,152 - 21.06% x (60,025 - 30,470) = 927.6 -> 928; 2026 7,316 -
/// 21.06% x (60,025 - 31,160) = 1,236.9 -> 1,237. 1 child, 30,000 USD (middle 30,025): 2024 4,213 - 15.98% x (30,025 -
/// 22,720) = 3,045.6 -> 3,046; 2025 4,328 - 15.98% x (30,025 - 23,350) = 3,261.3 -> 3,261; 2026 4,427 - 15.98% x (30,025 -
/// 23,890) = 3,446.6 -> 3,447. 1 child, 40,000 USD (middle 40,025): 2024 4,213 - 15.98% x 17,305 = 1,447.7 -> 1,448; 2025
/// 4,328 - 15.98% x 16,675 = 1,663.3 -> 1,663; 2026 4,427 - 15.98% x 16,135 = 1,848.6 -> 1,849. The rows of higher pay and of
/// no child have none.
fn federal_earned_income_credit(year: i32, filing: &str, children: u32, wages: i64) -> i64 {
    match (year, filing, children, wages) {
        (2024, "joint", 2, 60_000) => 561,
        (2025, "joint", 2, 60_000) => 928,
        (2026, "joint", 2, 60_000) => 1_237,
        (2024, "single", 1, 30_000) => 3_046,
        (2025, "single", 1, 30_000) => 3_261,
        (2026, "single", 1, 30_000) => 3_447,
        (2024, "head-of-household" | "surviving-spouse", 1, 40_000) => 1_448,
        (2025, "head-of-household" | "surviving-spouse", 1, 40_000) => 1_663,
        (2026, "head-of-household" | "surviving-spouse", 1, 40_000) => 1_849,
        _ => 0,
    }
}

/// `percent` of `amount`, half rounded up, in whole dollars as the returns have it.
fn share(amount: i64, percent: i64) -> i64 {
    (amount * percent + 50) / 100
}

/// The refundable credits that a return takes off what it owes, in whole dollars, from the pay as the income, for every
/// return of `RETURNS`: Hawaii's food/excise tax credit for each person on the return (the filer, the spouse of a joint
/// return and the children) by federal adjusted gross income (Form N-311, line 7,
/// https://files.hawaii.gov/tax/forms/2025/n311_i.pdf): 110 USD each at 30,000 USD, 90 USD at 40,000 USD for a status other
/// than single, nothing from 40,000 USD for a single filer and from 60,000 USD for the others; Idaho's food tax credit, 120 USD a person for
/// 2024 and 155 USD for 2025 and after (Form 40, line 43); and the earned income credits, shares of the federal credit above:
/// Oregon's 9%, Montana's 10% (20% from 2026) and Hawaii's 40%. The taxpayers here are born in 1988: no addition for age.
fn credits(state: &str, year: i32, filing: &str, children: u32, wages: &str) -> i64 {
    let persons = i64::from(children) + if filing == "joint" { 2 } else { 1 };
    let income: i64 = wages.parse().unwrap();
    let earned = federal_earned_income_credit(year, filing, children, income);
    match state {
        // 9% of the federal credit (none of the children of these rows is under three).
        "or" => share(earned, 9),
        // 10% of the federal credit, 20% from 2026.
        "mt" => share(earned, if year >= 2026 { 20 } else { 10 }),
        "hi" => {
            let each = match income {
                ..15_000 => 220,
                15_000..20_000 => 200,
                20_000..25_000 => 170,
                25_000..30_000 => 140,
                30_000..40_000 => 110,
                _ if filing == "single" => 0,
                40_000..50_000 => 90,
                50_000..60_000 => 70,
                _ => 0,
            };
            each * persons + share(earned, 40)
        }
        "id" => (if year == 2024 { 120 } else { 155 }) * persons,
        // Half of the federal credit (DR 0104CR line 5) and, for 2024 and 2025 only, the family affordability credit of each
        // child 6 to 16 (born 2015): the "Age 6 to 16" amount of the band of the income in steps of 5,000 USD from 15,000 USD
        // (25,000 USD joint), DR 0104CN: band 3 (income 30,000 USD single) 1,905 USD in 2024 and 1,949 USD in 2025; band 7
        // (60,000 USD joint) 1,245 USD and 1,274 USD; the 360,000 USD joint return is over the last band. No regular child
        // tax credit: the children are over 6.
        "co" => {
            let family = match (year, income, filing) {
                (2024, 30_000, _) => 1_905,
                (2025, 30_000, _) => 1_949,
                (2024, 60_000, "joint") => 1_245,
                (2025, 60_000, "joint") => 1_274,
                _ => 0,
            };
            share(earned, 50) + family * i64::from(children)
        }
        // 25% of the federal credit, the child income credit of each child by the band of the income (Table 4 of the
        // PIT-RC instructions: 25,001 to 50,000 USD, 50,001 to 75,000 and over 350,000; the 2025 amounts serve 2026), and
        // the low income comprehensive rebate (Table 1: the row 29,501 to 31,000 USD, for one exemption and for two) for
        // the income of 30,000 USD, which is the only one of these rows under its 36,000 USD limit.
        "nm" => {
            let table = year.min(2025);
            let child = match (income, table) {
                (..=50_000, 2024) => 414,
                (..=50_000, _) => 424,
                (..=75_000, 2024) => 207,
                (..=75_000, _) => 212,
                (_, 2024) => 25,
                (_, _) => 26,
            };
            let rebate = match (income <= 36_000, persons, table) {
                (false, _, _) => 0,
                (true, 1, 2024) => 44,
                (true, 1, _) => 45,
                (true, 2, 2024) => 61,
                (true, 2, _) => 63,
                _ => unreachable!("the rows with an income under the limit have one or two exemptions"),
            };
            share(earned, 25) + child * i64::from(children) + rebate
        }
        _ => 0,
    }
}

#[test]
fn the_returns_of_the_western_states_are_what_their_figures_make() {
    for &(state, year, filing, children, wages, withheld, taxable, tax, owed) in RETURNS {
        let book = resident(state, filing, children, year, wages, withheld);
        let (_, outcome) = run(&book, &format!("{}-04-16", year + 1));
        let who = format!("{state} {year} {filing} with {children} children on {wages}");
        assert_eq!(tally(&book, &outcome, year, &format!("{state}-withheld")), format!("{withheld}.00"), "{who}: withheld");
        assert_eq!(tally(&book, &outcome, year, &format!("{state}-taxable-income")), taxable, "{who}: taxable income");
        assert_eq!(tally(&book, &outcome, year, &format!("{state}-income-tax")), tax, "{who}: tax");
        let credit = credits(state, year, filing, children, wages);
        assert_eq!(outcome.owing(year, &format!("{state}-income-tax")), Some(usd(&book, owed) - usd(&book, &credit.to_string())), "{who}: owed, less {credit} of credits");
    }
}

/// (year, filing, children, wages, withheld, taxable income, tax on the schedule, exemption credits, mental health tax,
/// total tax, owed)
type CaliforniaReturn = (i32, &'static str, u32, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str);
const CALIFORNIA: &[CaliforniaReturn] = &[
    (2024, "single", 0, "30000", "1000", "24460.00", "382.00", "149.00", "none", "233.00", "-767.00"),
    (2024, "single", 0, "300000", "1000", "294460.00", "23927.00", "11.00", "none", "23916.00", "22916.00"),
    (2024, "single", 0, "1500000", "1000", "1494460.00", "165213.00", "none", "4945.00", "170158.00", "169158.00"),
    (2024, "joint", 2, "600000", "1000", "588920.00", "47854.00", "382.00", "none", "47472.00", "46472.00"),
    (2024, "separate", 0, "30000", "1000", "24460.00", "382.00", "149.00", "none", "233.00", "-767.00"),
    (2024, "separate", 0, "300000", "1000", "294460.00", "23927.00", "none", "none", "23927.00", "22927.00"),
    (2024, "head-of-household", 1, "40000", "1000", "28920.00", "363.00", "610.00", "none", "none", "-1000.00"),
    (2024, "surviving-spouse", 0, "60000", "1000", "48920.00", "763.00", "298.00", "none", "465.00", "-535.00"),
    (2024, "joint", 0, "1200000", "1000", "1188920.00", "111564.00", "none", "1889.00", "113453.00", "112453.00"),
    (2025, "single", 0, "30000", "1000", "24294.00", "375.00", "153.00", "none", "222.00", "-778.00"),
    (2025, "single", 0, "300000", "1000", "294294.00", "23808.00", "33.00", "none", "23775.00", "22775.00"),
    (2025, "single", 0, "1500000", "1000", "1494294.00", "164635.00", "none", "4943.00", "169578.00", "168578.00"),
    (2025, "joint", 2, "600000", "1000", "588588.00", "47616.00", "482.00", "none", "47134.00", "46134.00"),
    (2025, "separate", 0, "30000", "1000", "24294.00", "375.00", "153.00", "none", "222.00", "-778.00"),
    (2025, "separate", 0, "300000", "1000", "294294.00", "23808.00", "none", "none", "23808.00", "22808.00"),
    (2025, "head-of-household", 1, "40000", "1000", "28588.00", "350.00", "628.00", "none", "none", "-1000.00"),
    (2025, "surviving-spouse", 0, "60000", "1000", "48588.00", "750.00", "306.00", "none", "444.00", "-556.00"),
    (2025, "joint", 0, "1200000", "1000", "1188588.00", "110843.00", "none", "1886.00", "112729.00", "111729.00"),
    (2026, "single", 0, "30000", "1000", "24100.00", "367.00", "158.00", "none", "209.00", "-791.00"),
    (2026, "single", 0, "300000", "1000", "294100.00", "23669.00", "62.00", "none", "23607.00", "22607.00"),
    (2026, "single", 0, "1500000", "1000", "1494100.00", "163959.00", "none", "4941.00", "168900.00", "167900.00"),
    (2026, "joint", 2, "600000", "1000", "588200.00", "47338.00", "598.00", "none", "46740.00", "45740.00"),
    (2026, "separate", 0, "30000", "1000", "24100.00", "367.00", "158.00", "none", "209.00", "-791.00"),
    (2026, "separate", 0, "300000", "1000", "294100.00", "23669.00", "none", "none", "23669.00", "22669.00"),
    (2026, "head-of-household", 1, "40000", "1000", "28200.00", "335.00", "649.00", "none", "none", "-1000.00"),
    (2026, "surviving-spouse", 0, "60000", "1000", "48200.00", "735.00", "316.00", "none", "419.00", "-581.00"),
    (2026, "joint", 0, "1200000", "1000", "1188200.00", "110001.00", "none", "1882.00", "111883.00", "110883.00"),
];

#[test]
fn a_californians_return_has_the_schedule_of_the_status_the_credits_with_their_phase_out_and_the_one_percent_tax() {
    for &(year, filing, children, wages, withheld, taxable, tax, credits, mental, total, owed) in CALIFORNIA {
        let book = resident("ca", filing, children, year, wages, withheld);
        let (_, outcome) = run(&book, &format!("{}-04-16", year + 1));
        let who = format!("ca {year} {filing} with {children} children on {wages}");
        assert_eq!(tally(&book, &outcome, year, "ca-taxable-income"), taxable, "{who}: taxable income");
        assert_eq!(tally(&book, &outcome, year, "ca-income-tax"), tax, "{who}: tax on the schedule");
        assert_eq!(tally(&book, &outcome, year, "ca-exemption-credits"), credits, "{who}: exemption credits");
        assert_eq!(tally(&book, &outcome, year, "ca-mental-health-tax"), mental, "{who}: mental health services tax");
        assert_eq!(tally(&book, &outcome, year, "ca-total-tax"), total, "{who}: total");
        assert_eq!(outcome.owing(year, "ca-income-tax"), Some(usd(&book, owed)), "{who}: owed");
    }
}

#[test]
fn a_resident_of_a_state_that_taxes_no_wages_owes_the_state_nothing() {
    for state in ["ak", "nv", "wy"] {
        let root = format!("base USD
use std
use us
use us/{state}

entity me : person
  born 1988-04-12
  filing single
  lives us/{state}
  checking : deposit

entity acme : employer
");
        let book = inline(&[("book.ax", &root), ("journal.ax", "2025-02-01 checking <- acme 100_000 USD #wages
")]);
        let (_, outcome) = run(&book, "2026-04-16");
        assert_eq!(tally(&book, &outcome, 2025, "wages"), "100000.00", "{state}: the federal return is still figured");
        let names: Vec<&str> = outcome.owed.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["federal-income-tax"], "{state}: nothing is owed to the state");
    }
}

/// A Washington resident with a brokerage account, and the shares `bought` and `sold` for 1,000 shares of VTI at the
/// prices `buy` and `sell`, and a payment of 5,000 USD to the Department of Revenue.
fn washington(bought: &str, sold: &str, buy: &str, sell: &str) -> (axiom_model::Book, axiom_laws::Outcome) {
    let root = "base USD
use std
use us
use us/wa

commodity VTI : fund
  precision 4

entity me : person
  born 1988-04-12
  filing single
  lives us/wa
  checking : deposit
  fidelity : brokerage
";
    let journal = format!("{bought} checking -> fidelity 1_000 VTI @ {buy} USD
{sold} fidelity 1_000 VTI -> checking @ {sell} USD
2026-03-01 checking -> wa-dor 5_000 USD for 2025
");
    let book = inline(&[("book.ax", root), ("journal.ax", &journal)]);
    let (_, outcome) = run(&book, "2026-04-16");
    (book, outcome)
}

#[test]
fn washingtons_capital_gains_tax_is_seven_percent_over_the_standard_deduction_and_9_9_over_a_million_from_2025() {
    // 1,000 shares bought at 100 USD in 2022 and sold in 2025 at 500: a gain of 400,000, less the 2025 standard
    // deduction of 278,000, taxed at 7%: 122,000 x 7% = 8,540, and 5,000 was paid.
    let (book, outcome) = washington("2022-03-01", "2025-06-02", "100", "500");
    assert_eq!(tally(&book, &outcome, 2025, "wa-long-term-gains"), "400000.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-taxable-gains"), "122000.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-capital-gains-tax"), "8540.00");
    assert_eq!(outcome.owing(2025, "wa-capital-gains-tax"), Some(usd(&book, "3540")));
    // sold at 1,600: 1,500,000 of gain, 1,222,000 over the deduction: 7% of the first million (70,000) and 9.9% of
    // the 222,000 above it (21,978).
    let (book, outcome) = washington("2022-03-01", "2025-06-02", "100", "1600");
    assert_eq!(tally(&book, &outcome, 2025, "wa-taxable-gains"), "1222000.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-capital-gains-tax"), "91978.00");
    assert_eq!(outcome.owing(2025, "wa-capital-gains-tax"), Some(usd(&book, "86978")));
    // in 2024 the deduction was 270,000 and the whole gain was taxed at 7%: 1,230,000 x 7% = 86,100.
    let (book, outcome) = washington("2022-03-01", "2024-06-02", "100", "1600");
    assert_eq!(tally(&book, &outcome, 2024, "wa-taxable-gains"), "1230000.00");
    assert_eq!(tally(&book, &outcome, 2024, "wa-capital-gains-tax"), "86100.00");
}

#[test]
fn washington_taxes_neither_a_gain_of_a_year_or_less_nor_a_loss_it_does_not_carry() {
    let (book, outcome) = washington("2025-01-02", "2025-06-02", "100", "900");
    assert!(outcome.tally(2025, "wa-long-term-gains").is_none(), "held five months");
    assert!(outcome.owing(2025, "wa-capital-gains-tax").is_none_or(|o| o == usd(&book, "-5000")), "nothing is due, and the 5,000 USD paid is a refund");
    let (book, outcome) = washington("2022-03-01", "2025-06-02", "500", "100");
    assert_eq!(tally(&book, &outcome, 2025, "wa-long-term-gains"), "-400000.00", "a long-term loss is counted");
    assert!(outcome.tally(2025, "wa-taxable-gains").is_none(), "and brings the taxable gains to nothing");
    assert_eq!(outcome.owing(2025, "wa-capital-gains-tax"), Some(usd(&book, "-5000")));
}

#[test]
fn washington_leaves_real_estate_out_of_its_gains() {
    let root = "base USD
use std
use us
use us/wa

commodity VTI : fund
  precision 4

entity me : person
  born 1988-04-12
  filing single
  lives us/wa
  checking : deposit
  fidelity : brokerage
asset lot : property
entity seller : org
entity buyer : org
";
    let journal = "2022-03-01 checking -> fidelity 1_000 VTI @ 100 USD
2022-03-01 checking -> seller 100_000 USD #purchase of lot
2025-06-02 fidelity 1_000 VTI -> checking @ 500 USD
2025-06-02 checking <- buyer 700_000 USD #sale of lot
";
    let book = inline(&[("book.ax", root), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2026-04-16");
    assert_eq!(tally(&book, &outcome, 2025, "long-term-gains"), "1000000.00", "the federal return has both");
    assert_eq!(tally(&book, &outcome, 2025, "wa-long-term-gains"), "400000.00", "Washington has the shares only");
    assert_eq!(tally(&book, &outcome, 2025, "wa-capital-gains-tax"), "8540.00");
}

#[test]
fn a_part_year_resident_is_taxed_on_the_whole_year_and_nothing_is_apportioned() {
    let root = "base USD
use std
use us
use us/co

entity me : person
  born 1988-04-12
  filing single
  lives us until 2025-06-30
  lives us/co from 2025-07-01
  checking : deposit

entity acme : employer
";
    let journal = "2025-02-01 checking <- acme 30_000 USD #wages
2025-08-01 checking <- acme 30_000 USD #wages
";
    let book = inline(&[("book.ax", root), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2026-04-16");
    // 60,000 less the 15,750 standard deduction, at 4.4%: 44,250 x 4.4% = 1,947.
    assert_eq!(tally(&book, &outcome, 2025, "co-taxable-income"), "44250.00");
    assert_eq!(tally(&book, &outcome, 2025, "co-income-tax"), "1947.00");
}

#[test]
fn arizonas_dependent_credit_is_reduced_over_the_limit_and_gone_nineteen_thousand_over_it() {
    // Two children under 17, joint, 2025: 200 USD; the limit is 400,000 USD. At 300,000 USD the whole credit; at 405,000 USD,
    // 5,000 USD over is 5 steps of 5% (Table V, .75): 150 USD; at 500,000 USD, over 19,000 USD, none.
    for (wages, credit) in [("300000", "200.00"), ("405000", "150.00"), ("500000", "none")] {
        let book = resident("az", "joint", 2, 2025, wages, "1000");
        let (_, outcome) = run(&book, "2026-04-16");
        assert_eq!(tally(&book, &outcome, 2025, "az-dependent-credit"), credit, "{wages}");
        assert!(!outcome.diagnostics.iter().any(|d| d.message.contains("dependent credit is reduced at this income")));
    }
}
