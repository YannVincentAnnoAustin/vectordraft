//! What the seams above the underarm are: shoulders, armholes and necks.

use super::anatomy::{Hand, at, long, sag};
use super::find::{Around, Lines, Tube, joined};

/// A row of segments on a piece.
pub(super) type On = (usize, Vec<usize>);

#[derive(Clone, Debug, Default)]
pub(super) struct Roles {
    /// The shoulders by the pieces that are sewn together without the side seams: how many shoulders each
    /// group has, and their seams.
    pub shoulders: Vec<(usize, Vec<On>)>,
    pub armholes: Vec<On>,
    pub necks: Vec<On>,
    /// How many of those groups have a neck.
    pub necked: usize,
}

/// Does edge `e` of piece `i` look like a shoulder: rather level, not long, nearly straight?
pub(super) fn level(l: &Lines<'_>, i: usize, e: usize) -> bool {
    let (line, edge) = (&l.lines[i], &l.parts[i].edges[e]);
    let v = at(line, edge.to) - at(line, edge.from);
    let steepest = if l.parts[i].keen { 0.9 } else { 0.7 };
    v.y.abs() < steepest * v.x.abs() && v.hypot() < 25.0 && sag(line, &edge.segs) < 0.08 * v.hypot()
}

/// `taken` are edges, by piece and number, that a yoke is sewn to.
pub(super) fn roles(l: &Lines<'_>, tube: &Tube, taken: &[(usize, usize)]) -> Roles {
    let mut out = Roles::default();
    if tube.shape != Around::Bodice {
        return out;
    }
    let under = |s: &(usize, Hand)| tube.under.iter().any(|(u, _)| u == s);
    let mut shoulders: Vec<On> = vec![];
    for i in &tube.pieces {
        let part = &l.parts[*i];
        let edges = |list: &[usize]| list.iter().map(|e| (*i, part.edges[*e].segs.clone())).collect::<Vec<On>>();
        let mut rest = part.top.clone();
        let sewn = |h: &Hand| tube.pairs.iter().any(|p| p.holds((*i, *h)));
        let from_under: Vec<Hand> = Hand::BOTH.into_iter().filter(|h| under(&(*i, *h))).collect();
        let starts = if from_under.is_empty() { Hand::BOTH.into_iter().filter(sewn).collect() } else { from_under };
        let had = shoulders.len();
        for hand in starts {
            let order: Vec<usize> = if hand == Hand::Left { rest.clone() } else { rest.iter().rev().copied().collect() };
            // A shoulder falls to the armhole; a neck rises to it.
            let falls = |e: usize| {
                let v = at(&l.lines[*i], part.edges[e].to).y - at(&l.lines[*i], part.edges[e].from).y;
                if hand == Hand::Right { v > -0.3 } else { v < 0.3 }
            };
            let Some(at_shoulder) = order.iter().position(|e| level(l, *i, *e) && falls(*e) && !taken.contains(&(*i, *e))) else {
                // A raglan seam, or a panel that ends in the armhole.
                let count = order.len().min(1);
                out.armholes.extend(edges(&order[..count]));
                rest.retain(|e| !order[..count].contains(e));
                continue;
            };
            // A dart divides a shoulder.
            let many =
                order[at_shoulder..].iter().take_while(|e| level(l, *i, **e) && (**e == order[at_shoulder] || beside(l, *i, &order, **e))).count();
            out.armholes.extend(edges(&order[..at_shoulder]));
            shoulders.extend(edges(&order[at_shoulder..at_shoulder + many]));
            rest.retain(|e| !order[..at_shoulder + many].contains(e));
        }
        rest.retain(|e| !taken.contains(&(*i, *e)));
        if shoulders.len() > had || part.top.len() > 1 {
            out.necks.extend(edges(&rest));
        }
    }
    let across = |p: &super::find::Pair| under(&p.a) && under(&p.b);
    let inner: Vec<_> = tube.pairs.iter().filter(|p| !across(p)).copied().collect();
    for group in joined(&tube.pieces, &inner) {
        out.necked += usize::from(out.necks.iter().any(|(i, _)| group.contains(i)));
        let own: Vec<On> = shoulders.iter().filter(|(i, _)| group.contains(i)).cloned().collect();
        if !own.is_empty() {
            let ends = tube.under.iter().filter(|((i, _), _)| group.contains(i)).count().max(1);
            out.shoulders.push((ends, own));
        }
    }
    out
}

/// Is edge `e` divided from the one before it in `order` by a dart only?
fn beside(l: &Lines<'_>, i: usize, order: &[usize], e: usize) -> bool {
    let part = &l.parts[i];
    let Some(before) = order.iter().position(|o| *o == e).and_then(|k| k.checked_sub(1)).and_then(|k| order.get(k)) else { return false };
    let (a, b) = (&part.edges[*before], &part.edges[e]);
    part.darts.iter().any(|d| d.mouth == [a.to, b.from] || d.mouth == [b.to, a.from])
}

/// How long all of `list` are together.
pub(super) fn total(l: &Lines<'_>, list: &[On]) -> f64 {
    list.iter().map(|(i, s)| long(&l.lines[*i], s)).sum()
}
