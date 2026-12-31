//! Compile rack into an allocation-free, sample-clock execution plan.
use crate::rack::{ModuleKind, NodeId, Rack, RackError};
use std::{collections::BTreeMap, f64::consts::TAU};

#[derive(Debug, Clone)]
enum State {
    Sine { phase: f64 },
    Through,
    Output,
}

#[derive(Debug, Clone)]
struct Step {
    state: State,
    sources: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct RenderPlan {
    steps: Vec<Step>,
    values: Vec<f64>,
    rate: f64,
    monitor: f64,
    target: f64,
}

impl RenderPlan {
    pub fn compile(rack: &Rack, sample_rate: u32) -> Result<Self, RackError> {
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(RackError::InvalidSampleRate);
        }
        let order = rack.order()?;
        let index: BTreeMap<NodeId, usize> =
            order.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        let steps = order
            .iter()
            .map(|&id| {
                let state = match rack.kind(id).ok_or(RackError::UnknownNode)? {
                    ModuleKind::Sine => State::Sine { phase: 0.0 },
                    ModuleKind::Through => State::Through,
                    ModuleKind::Output => State::Output,
                };
                let sources = rack
                    .cables()
                    .filter(|c| c.destination.node == id)
                    .map(|c| index[&c.source.node])
                    .collect();
                Ok(Step { state, sources })
            })
            .collect::<Result<Vec<_>, RackError>>()?;
        Ok(Self {
            values: vec![0.0; steps.len()],
            steps,
            rate: f64::from(sample_rate),
            monitor: 0.0,
            target: 0.0,
        })
    }

    /// Explicit opt-in and conservative output ceiling.
    pub fn set_monitor(&mut self, value: f64) -> bool {
        if !value.is_finite() || !(0.0..=0.2).contains(&value) {
            return false;
        }
        self.target = value;
        true
    }

    pub fn sample(&mut self) -> f32 {
        let mut output = 0.0;
        for (index, step) in self.steps.iter_mut().enumerate() {
            let input = step.sources.iter().map(|&i| self.values[i]).sum::<f64>();
            self.values[index] = match &mut step.state {
                State::Sine { phase } => {
                    let value = (*phase * TAU).sin();
                    *phase = (*phase + 220.0 / self.rate).fract();
                    value
                }
                State::Through => input,
                State::Output => {
                    output += input;
                    0.0
                }
            };
        }
        self.monitor += (self.target - self.monitor) / (self.rate * 0.005);
        (output.clamp(-1.0, 1.0) * self.monitor) as f32
    }

    pub fn render(&mut self, output: &mut [f32]) {
        output.iter_mut().for_each(|v| *v = self.sample());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rack::{Cable, Port};

    fn connect(rack: &mut Rack, a: NodeId, b: NodeId) {
        rack.connect(Cable {
            source: Port { node: a, index: 0 },
            destination: Port { node: b, index: 0 },
        })
        .unwrap();
    }

    #[test]
    fn executes_in_signal_order_not_insert_order() {
        let mut rack = Rack::default();
        let out = rack.add(ModuleKind::Output).unwrap();
        let pass = rack.add(ModuleKind::Through).unwrap();
        let sine = rack.add(ModuleKind::Sine).unwrap();
        connect(&mut rack, sine, pass);
        connect(&mut rack, pass, out);
        assert!(matches!(
            RenderPlan::compile(&rack, 0),
            Err(RackError::InvalidSampleRate)
        ));
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        assert_eq!(plan.sample(), 0.0);
        assert!(!plan.set_monitor(f64::NAN));
        assert!(plan.set_monitor(0.2));
        let mut twin = plan.clone();
        let mut a = [0.0; 1024];
        let mut b = [0.0; 1024];
        plan.render(&mut a);
        for block in b.chunks_mut(99) {
            twin.render(block);
        }
        assert_eq!(a, b);
        assert!((a[0] - ((220.0 / 48000.0 * TAU).sin() * 0.2 / 240.0) as f32).abs() < 1e-8);
        assert!(a.iter().any(|v| v.abs() > 0.15));
        assert!(a.iter().all(|v| v.abs() <= 0.2 && v.is_finite()));
    }

    #[test]
    fn sources_sum_before_monitor_and_clip_only_at_output() {
        let mut rack = Rack::default();
        let first = rack.add(ModuleKind::Sine).unwrap();
        let second = rack.add(ModuleKind::Sine).unwrap();
        let out = rack.add(ModuleKind::Output).unwrap();
        connect(&mut rack, first, out);
        connect(&mut rack, second, out);
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.1);
        assert_eq!(plan.sample(), 0.0);
        let expected =
            2.0 * (220.0 / 48000.0 * TAU).sin() * (0.1 / 240.0 + (0.1 - 0.1 / 240.0) / 240.0);
        assert!((f64::from(plan.sample()) - expected).abs() < 1e-9);
        assert!((0..2048).all(|_| plan.sample().abs() <= 0.1));
    }

    #[test]
    fn disconnected_and_empty_racks_are_silent() {
        let mut rack = Rack::default();
        let mut empty = RenderPlan::compile(&rack, 48000).unwrap();
        empty.set_monitor(0.2);
        assert_eq!(empty.sample(), 0.0);
        rack.add(ModuleKind::Sine).unwrap();
        rack.add(ModuleKind::Output).unwrap();
        let mut plan = RenderPlan::compile(&rack, 48000).unwrap();
        plan.set_monitor(0.2);
        assert!((0..1024).all(|_| plan.sample() == 0.0));
    }
}
