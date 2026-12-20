use std::collections::HashMap;

use async_imap::{
    Session,
    imap_proto::{AttributeValue, Response},
};

use super::{
    Error, attributes,
    body_plan::{self, Plan, Sections},
    connect::Transport,
    pushed::Pushed,
    tagged,
    uid_set::uid_set,
};
use crate::domain::uid::Uid;

/// Each of `uids` as `Plan` fetches it, `(uid, raw)`: a `BODYSTRUCTURE`
/// first, then one fetch per set of sections their Plans share. A UID the
/// server did not answer for is left out.
pub async fn fetch(
    session: &mut Session<Box<dyn Transport>>,
    pushed: &mut Vec<Pushed>,
    uids: &[Uid],
) -> Result<Vec<(Uid, Vec<u8>)>, Error> {
    let mut plans: Vec<(Uid, Plan)> = Vec::new();
    let command = format!("UID FETCH {} (UID BODYSTRUCTURE)", uid_set(uids));
    tagged::run(session, pushed, command, |response| {
        let Response::Fetch(_, attributes) = response else {
            return false;
        };

        plans.extend(plan(attributes));
        true
    })
    .await?;

    let mut groups: Vec<(String, Vec<Uid>)> = Vec::new();
    for (uid, plan) in &plans {
        let items = plan.items();
        match groups.iter_mut().find(|(i, _)| *i == items) {
            Some((_, uids)) => uids.push(*uid),
            None => groups.push((items, vec![*uid])),
        }
    }

    // A Message's sections may come over several `FETCH` answers, and its
    // flags, changed elsewhere, in one that holds none.
    let mut answered: HashMap<Uid, Sections> = HashMap::new();
    for (items, uids) in groups {
        let command = format!("UID FETCH {} {items}", uid_set(&uids));
        tagged::run(session, pushed, command, |response| {
            let Response::Fetch(_, attributes) = response else {
                return false;
            };

            if let Some(uid) = attributes::uid(attributes) {
                answered
                    .entry(uid)
                    .or_default()
                    .extend(sections(attributes));
            }

            true
        })
        .await?;
    }

    let bodies = plans.iter().filter_map(|(uid, plan)| {
        let raw = plan.assemble(answered.get(uid)?)?;
        Some((*uid, raw))
    });
    Ok(bodies.collect())
}

fn plan(attributes: &[AttributeValue<'_>]) -> Option<(Uid, Plan)> {
    let plan = Plan::of(attributes::structure(attributes)?);
    Some((attributes::uid(attributes)?, plan))
}

fn sections(attributes: &[AttributeValue<'_>]) -> impl Iterator<Item = (String, Vec<u8>)> {
    attributes.iter().filter_map(|a| match a {
        AttributeValue::BodySection {
            section,
            data: Some(data),
            ..
        } => Some((body_plan::key(section.as_ref())?, data.to_vec())),
        _ => None,
    })
}
