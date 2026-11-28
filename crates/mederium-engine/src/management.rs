use mederium_domain::Error;

/// Accepted revisions never roll back; a failed chain rebases onto applied state.
pub fn accept_revision(
    accepted: i64,
    applied: i64,
    pending: bool,
    expected_accepted: i64,
    expected_applied: i64,
) -> Result<(i64, i64), Error> {
    if accepted < 0 || applied < 0 || applied > accepted {
        return Err(Error::InvalidInput);
    }
    if accepted != expected_accepted || applied != expected_applied {
        return Err(Error::Conflict);
    }
    Ok((
        accepted.checked_add(1).ok_or(Error::Overflow)?,
        if pending { accepted } else { applied },
    ))
}
