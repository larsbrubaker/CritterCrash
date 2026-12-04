//! The stick message the controller page sends, and its parser.
//!
//! One WebSocket text message per update: `{"l":[x,y],"r":[x,y]}`, each number in −1..1 with
//! x right and y up (forward) positive, written with up to 3 decimals. Whitespace is allowed.
//! A message that does not parse is ignored; a number outside −1..1 is clamped into it.

/// Both sticks from one message: `(left, right)`, each `[x, y]` clamped to −1..1.
pub(crate) type Sticks = ([f32; 2], [f32; 2]);

/// Parses one stick message, or `None` when it is not one.
pub(crate) fn parse(text: &str) -> Option<Sticks> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let body = compact.strip_prefix('{')?.strip_suffix('}')?;
    let mut left = None;
    let mut right = None;
    let mut rest = body;
    while !rest.is_empty() {
        let (key, after) = rest.strip_prefix('"')?.split_once("\":")?;
        let inner = after.strip_prefix('[')?;
        let (pair, tail) = inner.split_once(']')?;
        let stick = parse_pair(pair)?;
        match key {
            "l" => left = Some(stick),
            "r" => right = Some(stick),
            _ => return None,
        }
        rest = match tail.strip_prefix(',') {
            Some(more) if !more.is_empty() => more,
            Some(_) => return None,
            None if tail.is_empty() => tail,
            None => return None,
        };
    }
    Some((left?, right?))
}

/// Parses `x,y` into a clamped stick, refusing anything but two finite numbers.
fn parse_pair(pair: &str) -> Option<[f32; 2]> {
    let (x, y) = pair.split_once(',')?;
    Some([parse_axis(x)?, parse_axis(y)?])
}

fn parse_axis(text: &str) -> Option<f32> {
    let value: f32 = text.parse().ok()?;
    value.is_finite().then(|| value.clamp(-1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_both_sticks_in_either_order() {
        assert_eq!(
            parse(r#"{"l":[0.5,-0.25],"r":[-1,1]}"#),
            Some(([0.5, -0.25], [-1.0, 1.0]))
        );
        assert_eq!(
            parse(r#" { "r" : [0.1, 0.2] , "l" : [0.3, 0.4] } "#),
            Some(([0.3, 0.4], [0.1, 0.2]))
        );
    }

    #[test]
    fn refuses_what_is_not_a_stick_message() {
        for bad in [
            "",
            "{}",
            "hello",
            r#"{"l":[0,0]}"#,
            r#"{"l":[0,0],"r":[0]}"#,
            r#"{"l":[0,0],"r":[0,0,0]}"#,
            r#"{"l":[0,0],"r":[NaN,0]}"#,
            r#"{"l":[0,0],"r":[inf,0]}"#,
            r#"{"l":[0,0],"r":[0,0],}"#,
            r#"{"l":[0,0],"r":[0,0],"q":[0,0]}"#,
            r#"{"l":[0,0]"r":[0,0]}"#,
        ] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn clamps_out_of_range_numbers() {
        assert_eq!(
            parse(r#"{"l":[5,-3],"r":[1e9,-0.5]}"#),
            Some(([1.0, -1.0], [1.0, -0.5]))
        );
    }
}
