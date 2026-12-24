//! OperatorRequirementRules and OperatorResetRules. Amount order is part of the response.
use super::*;
const XP: [i64; 101] = [
    0, 0, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 300, 300, 300, 300, 300, 300, 300, 300,
    300, 300, 1200, 1200, 1200, 1200, 1200, 1600, 2000, 2400, 2800, 3200, 3500, 3800, 4100, 4400,
    4700, 5100, 5500, 6000, 6500, 7000, 7500, 8000, 8500, 9000, 9500, 10100, 10700, 11400, 12100,
    12800, 13500, 14200, 14900, 15600, 16300, 17100, 17900, 18800, 19700, 20600, 21500, 22400,
    23300, 24200, 25100, 26100, 27100, 28300, 29500, 30700, 31900, 33100, 34300, 35500, 36700,
    38700, 40700, 42700, 44700, 46700, 48700, 50700, 52700, 54700, 56700, 60200, 63700, 67200,
    70700, 74200, 77200, 80200, 83200, 86200, 89200, 92200, 95200, 98200, 101200,
];
type Breakthrough = (i64, &'static [(&'static str, i64)], i64);
const BREAKS: [Breakthrough; 9] = [
    (10, &[("jianjia", 4)], 20_000),
    (20, &[("jianjia", 8)], 50_000),
    (30, &[("jianjia", 12), ("yuanyu", 10)], 80_000),
    (40, &[("jianjia", 40), ("yuanyu", 30)], 100_000),
    (
        50,
        &[("jianjia", 60), ("diguanghe", 40), ("zuigucao", 30)],
        200_000,
    ),
    (60, &[("jianjia", 90), ("diguanghe", 60)], 200_000),
    (70, &[("jianjia", 120), ("jincuodao", 80)], 300_000),
    (80, &[("jianjia", 160), ("yingqiongyao", 105)], 300_000),
    (90, &[("ziyunying", 160), ("qingtingyan", 120)], 400_000),
];
const ELITE: [[i64; 6]; 16] = [
    [20, 0, 0, 0, 0, 0],
    [40, 0, 0, 0, 0, 0],
    [60, 50, 0, 0, 0, 0],
    [60, 80, 0, 0, 0, 0],
    [0, 80, 120, 0, 0, 0],
    [0, 100, 150, 0, 0, 0],
    [0, 120, 180, 0, 0, 0],
    [0, 140, 210, 0, 0, 0],
    [0, 0, 240, 360, 0, 0],
    [0, 0, 260, 390, 0, 0],
    [0, 0, 280, 420, 0, 0],
    [0, 0, 0, 440, 660, 0],
    [0, 0, 0, 460, 690, 0],
    [0, 0, 0, 480, 720, 0],
    [0, 0, 0, 0, 600, 900],
    [0, 0, 0, 0, 750, 1200],
];
const MONEY: [i64; 16] = [
    30_000, 50_000, 80_000, 80_000, 80_000, 100_000, 100_000, 100_000, 150_000, 150_000, 150_000,
    200_000, 300_000, 300_000, 300_000, 350_000,
];
const ITEMS: [[&str; 6]; 3] = [
    [
        "juanshan",
        "cuishan",
        "jinsishan",
        "yushan",
        "xianmenshan",
        "beihuifengshan",
    ],
    [
        "zhuojiu",
        "qingjiu",
        "baimozhijiu",
        "lingshanquan",
        "bawanglei",
        "mulanzhuilu",
    ],
    [
        "tongjing",
        "liubojing",
        "liujinjing",
        "baoshijing",
        "shuijing",
        "xinghanjing",
    ],
];
const HEART: [i64; 24] = [
    2, 3, 5, 5, 5, 5, 15, 15, 15, 15, 15, 30, 20, 20, 20, 25, 25, 40, 40, 40, 40, 40, 40, 80,
];
const BOOKS: [&str; 3] = ["liutaobingshu", "bingshuquanjuan", "bingshucanjuan"];
#[derive(Default)]
pub struct Cost {
    pub items: Amounts,
    pub heart: i64,
    pub xp: i64,
    pub money: i64,
}
impl Cost {
    fn add(&mut self, id: &str, n: i64) {
        *self.items.entry(id.into()).or_default() += n;
    }
    pub(super) fn level(&mut self, from: i64, to: i64, c: &Value, skip: bool) {
        self.xp += XP[(from + 1) as usize..=to as usize].iter().sum::<i64>();
        let sub = s(&c["sub_prof"][0]);
        for (level, items, money) in BREAKS {
            if from > level || to <= level || skip && from == level {
                continue;
            }
            for &(id, n) in items {
                self.add(id, n)
            }
            self.money += money;
            let extra = match level {
                70 => match sub {
                    "pojun" => "tietaigong",
                    "longdun" => "caiwendun",
                    "qihuang" => "qingtongdao",
                    "shenji" => "zhentiangu",
                    "guidao" => "menghunlan",
                    _ => continue,
                },
                80 => match sub {
                    "pojun" => "xijiaogong",
                    "longdun" => "yuguidun",
                    "qihuang" => "yinwendao",
                    "shenji" => "panlonggu",
                    "guidao" => "fujunhaitang",
                    _ => continue,
                },
                _ => continue,
            };
            self.add(extra, 30);
        }
    }
    pub(super) fn elite(&mut self, from: i64, to: i64, c: &Value) {
        let group = match s(&c["prof"][0]) {
            "风" | "火" => 0,
            "水" | "地" => 1,
            _ => 2,
        };
        for level in (from + 1).max(2)..=to {
            let i = (level - 2) as usize;
            for (key, n) in ITEMS[group].iter().zip(ELITE[i]) {
                if n > 0 {
                    self.add(key, n)
                }
            }
            self.money += MONEY[i];
        }
    }
    pub(in crate::operator) fn stars(&mut self, from: i64, to: i64) {
        self.heart = HEART[(from - 1) as usize..(to - 1) as usize].iter().sum();
        self.money = self.heart * 2000;
    }
    pub(in crate::operator) fn awaken(&mut self) {
        self.add("zhuangjinboli", 1);
        self.heart = 100;
        self.money = 300000;
    }
    pub(super) fn books(&mut self, stock: &Stock) -> Option<i64> {
        let [large, whole, part] = BOOKS.map(|id| count(stock, id).clamp(0, MAX));
        let need = (self.xp + 99) / 100;
        let mut best = None;
        for a in 0..=large.min((need + 99) / 100) {
            let remaining = (need - 100 * a).max(0);
            let floor = whole.min(remaining / 10);
            for b in [floor, whole.min(floor + 1), 0, whole] {
                let c = part.min((remaining - 10 * b).max(0));
                let supplied = 100 * a + 10 * b + c;
                // Minimize excess, then prefer large books and complete volumes.
                if supplied >= need {
                    best = best.max(Some((-supplied, a, b, c)))
                }
            }
        }
        let (negative, a, b, c) = best?;
        for (id, n) in BOOKS.into_iter().zip([a, b, c]) {
            if n > 0 {
                self.add(id, n)
            }
        }
        Some(-negative * 100 - self.xp)
    }
    pub(super) fn refund(level: i64, elite: i64, stage: Option<i64>, c: &Value) -> Self {
        let mut cost = Self::default();
        cost.level(1, level, c, false);
        if (10..=90).contains(&level) && level % 10 == 0 && stage == Some(level / 10) {
            let xp = cost.xp;
            cost.level(level, level + 1, c, false);
            cost.xp = xp;
        }
        cost.elite(1, elite, c);
        cost.add(BOOKS[1], cost.xp / 1000);
        cost.add(BOOKS[2], (cost.xp % 1000) / 100);
        cost.add(BOOKS[0], 0);
        cost
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refund_boundary_and_cap() {
        let cat = json!({"prof":["火"],"sub_prof":["pojun"]});
        let base = Cost::refund(40, 2, Some(3), &cat);
        assert_eq!(
            (
                base.xp,
                base.money,
                base.items["jianjia"],
                base.items["juanshan"]
            ),
            (65600, 180000, 24, 20)
        );
        let broken = Cost::refund(40, 2, Some(4), &cat);
        assert_eq!((broken.xp, broken.items["jianjia"]), (65600, 64));
        let cap = Cost::refund(100, 17, Some(9), &cat);
        assert_eq!(
            (cap.xp, cap.items["beihuifengshan"], cap.items["tietaigong"]),
            (2386300, 2100, 30)
        );
    }
    #[test]
    fn books_minimize_waste_then_prefer_large() {
        let mut stock = Stock::default();
        for key in BOOKS {
            stock.entries.entry(key.into()).or_default().count = 12;
        }
        let mut c = Cost {
            xp: 11200,
            ..Default::default()
        };
        assert_eq!(c.books(&stock), Some(0));
        assert_eq!(BOOKS.map(|k| c.items[k]), [1, 1, 2]);
        assert_eq!(c.books(&Stock::default()), None);
    }
}
