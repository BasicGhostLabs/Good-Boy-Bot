//! Banners: the drawn top of a card (a wallet, a level-up, a giveaway). Good Boy's navy with the server's color,
//! a picture or icon on the left, big words, and up to three small boxes of numbers.

use crate::{data_uri, esc, hex, png, width, DISPLAY_800, FIGTREE_600};

/// What goes on a banner.
pub struct Banner<'a> {
    /// The small capitals line on top (WALLET, LEVEL UP, GIVEAWAY).
    pub kicker: &'a str,
    pub title: &'a str,
    pub sub: &'a str,
    /// The member's picture. None shows `icon`, or their initials.
    pub avatar: Option<&'a [u8]>,
    /// A drawing in place of a picture: "gift" or "coin".
    pub icon: Option<&'a str>,
    /// Big on the right: (small label, the number), drawn in a circle when `round`.
    pub badge: Option<(&'a str, &'a str)>,
    pub round: bool,
    /// Small boxes under the words: (label, value).
    pub stats: &'a [(&'a str, &'a str)],
    /// The server's color (#rrggbb), else Good Boy gold.
    pub accent: Option<&'a str>,
}

const W: f32 = 800.0;

/// The banner as SVG.
pub fn banner_svg(b: &Banner) -> String {
    let accent = b.accent.and_then(hex).unwrap_or_else(|| "#f5b82e".into());
    let h: f32 = if b.stats.is_empty() { 200.0 } else { 290.0 };
    let mut s = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{W}" height="{h}" viewBox="0 0 {W} {h}">
<defs>
<linearGradient id="bg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="{W}" y2="{h}"><stop offset="0" stop-color="#22336a"/><stop offset="1" stop-color="#0e1530"/></linearGradient>
<clipPath id="card"><rect width="{W}" height="{h}" rx="22"/></clipPath>
<clipPath id="face"><circle cx="100" cy="100" r="60"/></clipPath>
<g id="paw"><ellipse cx="-9" cy="-4" rx="4" ry="5"/><ellipse cx="0" cy="-9" rx="4" ry="5"/><ellipse cx="9" cy="-4" rx="4" ry="5"/><path d="M0 0c-6 0-10 6-10 9 0 3 4 4 10 4s10-1 10-4c0-3-4-9-10-9z"/></g>
</defs>
<rect width="{W}" height="{h}" rx="22" fill="url(#bg)"/>
<g clip-path="url(#card)" fill="{accent}" opacity="0.07"><use href="#paw" x="560" y="40" transform="rotate(18 560 40)"/><use href="#paw" x="640" y="150" transform="rotate(-12 640 150)"/><use href="#paw" x="740" y="70" transform="rotate(25 740 70)"/><use href="#paw" x="470" y="170" transform="rotate(-20 470 170)"/></g>
<g clip-path="url(#card)"><rect width="{W}" height="6" fill="{accent}"/></g>
"##
    );
    // the picture (or drawing) in its ring
    s.push_str(&format!(r##"<circle cx="100" cy="100" r="66" fill="#0b1020"/><circle cx="100" cy="100" r="63" fill="none" stroke="{accent}" stroke-width="5"/>
"##));
    match (b.avatar.and_then(data_uri), b.icon) {
        (Some(uri), _) => s.push_str(&format!(
            r#"<image x="40" y="40" width="120" height="120" preserveAspectRatio="xMidYMid slice" clip-path="url(#face)" xlink:href="{uri}"/>
"#
        )),
        (None, Some("gift")) => s.push_str(&format!(r##"<g transform="translate(100 104)"><rect x="-34" y="-12" width="68" height="44" rx="6" fill="{accent}"/><rect x="-40" y="-26" width="80" height="18" rx="5" fill="{accent}"/><rect x="-6" y="-26" width="12" height="58" fill="#5b8cff"/><path d="M0 -26c-10-20-34-14-24 0M0 -26c10-20 34-14 24 0" fill="none" stroke="#5b8cff" stroke-width="7" stroke-linecap="round"/></g>
"##)),
        (None, Some("coin")) => s.push_str(&format!(r##"<circle cx="100" cy="100" r="40" fill="{accent}"/><text x="100" y="101" font-family="'GB Display 800', sans-serif" font-size="44" fill="#0b1020" text-anchor="middle" dominant-baseline="central">$</text>
"##)),
        _ => {
            let initials: String = b.title.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>().to_uppercase();
            s.push_str(&format!(r##"<g clip-path="url(#face)"><rect x="40" y="40" width="120" height="120" fill="{accent}"/></g><text x="100" y="102" font-family="'GB Display 800', sans-serif" font-size="44" fill="#0b1020" text-anchor="middle" dominant-baseline="central">{}</text>
"##, esc(&initials)));
        }
    }
    // the words, shortened to fit beside the badge
    let room = if b.badge.is_some() { 400.0 } else { 560.0 };
    let fit = |font: &[u8], size: f32, text: &str| -> String {
        let mut t: Vec<char> = text.chars().collect();
        let full = t.len();
        while width(font, size, &t.iter().collect::<String>()) > room && t.len() > 3 {
            t.pop();
        }
        let mut out: String = t.iter().collect();
        if t.len() != full {
            out.push('…');
        }
        esc(&out)
    };
    s.push_str(&format!(
        r##"<text x="196" y="72" font-family="'GB Figtree 600', sans-serif" font-size="15" letter-spacing="2.5" fill="#ffd56a">{}</text>
<text x="196" y="112" font-family="'GB Display 800', sans-serif" font-size="36" fill="#ffffff">{}</text>
<text x="196" y="144" font-family="'GB Figtree 600', sans-serif" font-size="18" fill="#aab6e0">{}</text>
"##,
        esc(&b.kicker.to_uppercase()),
        fit(DISPLAY_800, 36.0, b.title),
        fit(FIGTREE_600, 18.0, b.sub)
    ));
    if let Some((label, value)) = b.badge {
        if b.round {
            s.push_str(&format!(r##"<circle cx="700" cy="100" r="58" fill="{accent}"/><text x="700" y="78" font-family="'GB Figtree 600', sans-serif" font-size="13" letter-spacing="2" fill="#0b1020" text-anchor="middle">{}</text><text x="700" y="114" font-family="'GB Display 800', sans-serif" font-size="{}" fill="#0b1020" text-anchor="middle">{}</text>
"##, esc(&label.to_uppercase()), if value.chars().count() > 3 { 30 } else { 46 }, esc(value)));
        } else {
            let size = if width(DISPLAY_800, 40.0, value) > 220.0 { 30.0 } else { 40.0 };
            s.push_str(&format!(r##"<text x="756" y="76" font-family="'GB Figtree 600', sans-serif" font-size="14" letter-spacing="2" fill="#aab6e0" text-anchor="end">{}</text><text x="756" y="120" font-family="'GB Display 800', sans-serif" font-size="{size}" fill="{accent}" text-anchor="end">{}</text>
"##, esc(&label.to_uppercase()), esc(value)));
        }
    }
    // the small boxes
    let n = b.stats.len().min(3);
    if n > 0 {
        let (x0, gap) = (40.0f32, 14.0f32);
        let bw = (W - 2.0 * x0 - gap * (n as f32 - 1.0)) / n as f32;
        for (k, (label, value)) in b.stats.iter().take(3).enumerate() {
            let x = x0 + k as f32 * (bw + gap);
            s.push_str(&format!(r##"<rect x="{x}" y="190" width="{bw}" height="72" rx="14" fill="#ffffff" fill-opacity="0.07"/><text x="{}" y="218" font-family="'GB Figtree 600', sans-serif" font-size="15" fill="#aab6e0">{}</text><text x="{}" y="248" font-family="'GB Display 700', sans-serif" font-size="24" fill="#ffffff">{}</text>
"##, x + 18.0, esc(label), x + 18.0, esc(value)));
        }
    }
    s.push_str("</svg>");
    s
}

/// The banner as a PNG. None if it can't be drawn (the card's words still say it all).
pub fn banner(b: &Banner) -> Option<Vec<u8>> {
    png(&banner_svg(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_banner_draws_with_and_without_its_parts() {
        let full = Banner {
            kicker: "Wallet",
            title: "A member with a very long name that does not fit at all on one line",
            sub: "Rank #4 in A Basic Discord Server",
            avatar: None,
            icon: None,
            badge: Some(("Coins", "12,480")),
            round: false,
            stats: &[("Daily streak", "9 days"), ("Streak shields", "2"), ("Family wallet", "3,100")],
            accent: Some("#ff7ad9"),
        };
        assert!(banner(&full).is_some_and(|p| p.starts_with(&[0x89, b'P', b'N', b'G'])));
        assert!(banner_svg(&full).contains('…'));
        let plain = Banner {
            kicker: "Giveaway",
            title: "Nitro <Classic>",
            sub: "",
            avatar: None,
            icon: Some("gift"),
            badge: None,
            round: false,
            stats: &[],
            accent: None,
        };
        assert!(banner_svg(&plain).contains("Nitro &lt;Classic&gt;"));
        assert!(banner(&plain).is_some());
    }
}
