use sc_agent_config::Probe;
use sc_agent_types::{Cancel, Error, Failure};
use std::sync::Arc;

pub(super) fn model_ids(probe: &Probe, cancel: &Arc<Cancel>) -> Result<Vec<String>, Error> {
    let send = sc_agent_http::sender(cancel);
    let request = sc_agent_root::api(probe.wire).decision.models();
    let reply = send(&request, &probe.target, probe.timeout).map_err(|failure| match failure {
        Failure::Timeout(error) | Failure::Other(error) => error,
    })?;
    sc_agent_types::model_ids(&reply)
}
