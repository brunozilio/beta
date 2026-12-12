use super::found::Kind;
use super::link::{Connection, Linked, Located};

const LITERALS_TO_INFER: usize = 2;

fn segments(path: &str) -> Vec<&str> {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .collect()
}

fn same(a: &[&str], b: &[&str]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x == y || *x == "*" || *y == "*")
}

fn fits(call: &str, route: &str) -> Option<bool> {
    let (call, route) = (segments(call), segments(route));
    if !route.iter().any(|segment| *segment != "*") {
        return None;
    }
    if same(&call, &route) {
        return Some(true);
    }
    let suffix = call.len() > route.len() && same(&call[call.len() - route.len()..], &route);
    let trailing = route.len() == call.len() + 1
        && route.last() == Some(&"*")
        && same(&call, &route[..call.len()]);
    (suffix || trailing).then_some(false)
}

fn methods(call: &str, route: &str) -> Option<bool> {
    let known = call != "ANY" && route != "ANY";
    match known && call != route {
        true => None,
        false => Some(known),
    }
}

fn literal(route: &str) -> usize {
    segments(route)
        .iter()
        .filter(|segment| **segment != "*")
        .count()
}

fn best<'a>(
    call: &Located,
    exposed: &[&'a Located],
    addressed: &[(usize, usize)],
) -> Vec<(&'a Located, bool)> {
    let mut chosen: Vec<(&Located, bool)> = Vec::new();
    for route in exposed.iter().filter(|route| route.repo != call.repo) {
        let Some(exact) = fits(&call.found.name, &route.found.name) else {
            continue;
        };
        let Some(known) = methods(call.found.method, route.found.method) else {
            continue;
        };
        let read = exact && known;
        let named = addressed.contains(&(call.repo, route.repo));
        if !read && !named && literal(&route.found.name) < LITERALS_TO_INFER {
            continue;
        }
        if chosen.first().is_some_and(|(_, held)| *held && !read) {
            continue;
        }
        if chosen.first().is_some_and(|(_, held)| read && !*held) {
            chosen.clear();
        }
        chosen.push((route, read));
    }
    chosen
}

pub fn routes(items: &[Located], addressed: &[(usize, usize)], linked: &mut Linked) {
    let exposed: Vec<&Located> = items
        .iter()
        .filter(|item| item.found.kind == Kind::Exposes)
        .collect();
    for call in items.iter().filter(|item| item.found.kind == Kind::Calls) {
        let own = exposed.iter().any(|route| {
            route.repo == call.repo && fits(&call.found.name, &route.found.name) == Some(true)
        });
        if own {
            continue;
        }
        let chosen = best(call, &exposed, addressed);
        let sure = chosen
            .windows(2)
            .all(|pair| pair[0].0.repo == pair[1].0.repo);
        match chosen.first() {
            Some((route, read)) => linked.add(Connection {
                from: call.repo,
                to: route.repo,
                what: format!("{} {}", route.found.method, route.found.name),
                read: *read && sure,
                from_at: call.at(),
                to_at: route.at(),
                more: 0,
            }),
            None => linked.loose(
                call.repo,
                format!("{} {}", call.found.method, call.found.name),
                call.at(),
                true,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_fits_a_route_whole_by_its_end_or_without_its_last_parameter() {
        assert_eq!(
            fits("/orders/*", "/orders/{id}".replace("{id}", "*").as_str()),
            Some(true)
        );
        assert_eq!(fits("/api/v1/orders/1", "/orders/*"), Some(false));
        assert_eq!(fits("/carts", "/carts/*"), Some(false));
        assert_eq!(fits("/carts", "/*"), None);
        assert_eq!(fits("/a/b", "/c/b"), None);
        assert_eq!(methods("GET", "POST"), None);
        assert_eq!(methods("ANY", "POST"), Some(false));
        assert_eq!(methods("GET", "GET"), Some(true));
        assert_eq!(literal("/api/orders/*"), 2);
    }
}
