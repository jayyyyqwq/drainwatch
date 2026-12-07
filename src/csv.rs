//! Reading and writing `t,height_m,inflow_m3s` files.

use crate::sim::Reading;

const HEADER: &str = "t,height_m,inflow_m3s";

pub fn parse(text: &str) -> Result<Vec<Reading>, String> {
    // Spreadsheet exports often start with a UTF-8 byte order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty());
    match lines.next() {
        Some((_, h)) if h.trim() == HEADER => {}
        _ => return Err(format!("first line must be exactly {HEADER:?}")),
    }
    let mut out = Vec::new();
    for (i, line) in lines {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        if cells.len() != 3 {
            return Err(format!(
                "line {}: expected 3 columns, got {}",
                i + 1,
                cells.len()
            ));
        }
        let num = |s: &str| -> Result<f64, String> {
            s.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("line {}: {s:?} is not a number", i + 1))
        };
        out.push(Reading {
            t: num(cells[0])?,
            height: num(cells[1])?,
            inflow: num(cells[2])?,
        });
    }
    if out.is_empty() {
        return Err("no readings".into());
    }
    if out.windows(2).any(|w| w[1].t <= w[0].t) {
        return Err("timestamps must strictly increase".into());
    }
    Ok(out)
}

pub fn render(readings: &[Reading]) -> String {
    let mut s = String::from(HEADER);
    s.push('\n');
    for r in readings {
        s.push_str(&format!("{},{:.5},{:.7}\n", r.t, r.height, r.inflow));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let r = vec![
            Reading {
                t: 0.0,
                height: 0.08,
                inflow: 0.0015,
            },
            Reading {
                t: 10.0,
                height: 0.081,
                inflow: 0.0016,
            },
        ];
        let back = parse(&render(&r)).unwrap();
        assert_eq!(back.len(), 2);
        assert!((back[1].height - 0.081).abs() < 1e-9);
    }

    #[test]
    fn accepts_a_byte_order_mark() {
        let text = "\u{feff}t,height_m,inflow_m3s\n0,0.1,0.001\n";
        assert_eq!(parse(text).unwrap().len(), 1);
    }

    #[test]
    fn rejects_bad_files() {
        assert!(parse("").is_err());
        assert!(parse("a,b,c\n1,2,3\n").is_err());
        assert!(parse("t,height_m,inflow_m3s\n1,2\n").is_err());
        assert!(parse("t,height_m,inflow_m3s\n1,x,3\n").is_err());
        assert!(parse("t,height_m,inflow_m3s\n1,NaN,3\n").is_err());
        assert!(parse("t,height_m,inflow_m3s\n").is_err());
        assert!(parse("t,height_m,inflow_m3s\n5,1,1\n5,1,1\n").is_err());
    }
}
