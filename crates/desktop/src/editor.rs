use signalweft_dsp::{
    plan::RenderPlan,
    rack::{Cable, ModuleKind, NodeId, Port, Rack},
};
use signalweft_patch_format::{
    AuthoredTimeline, CablePresentationMap, Metadata, ScalarSettingsMap, ValidatedPatch,
    compile_timeline,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub const W: f32 = 1000.0;
pub const H: f32 = 650.0;
const CW: f32 = 168.0;
const CH: f32 = 106.0;
pub const MAX_NATIVE_NODES: usize = 64;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone)]
pub struct PortableIdentity {
    pub ids: BTreeMap<u32, NodeId>,
    pub next: u32,
    pub metadata: Metadata,
    pub coordinates: BTreeMap<NodeId, (u32, u32)>,
    pub scalars: ScalarSettingsMap,
    pub timeline: AuthoredTimeline,
    pub presentation: CablePresentationMap,
    origin: Point,
    display_origin: Point,
    scale: f32,
}
impl PortableIdentity {
    fn from_positions(
        ids: BTreeMap<u32, NodeId>,
        next: u32,
        metadata: Metadata,
        coordinates: BTreeMap<NodeId, (u32, u32)>,
    ) -> Self {
        let outside = coordinates
            .values()
            .any(|&(x, y)| !(232..=822).contains(&x) || !(100..=459).contains(&y));
        let (origin, display_origin, scale) = if outside {
            let min_x = coordinates.values().map(|p| p.0).min().unwrap_or(0) as f32;
            let max_x = coordinates.values().map(|p| p.0).max().unwrap_or(0) as f32;
            let min_y = coordinates.values().map(|p| p.1).min().unwrap_or(0) as f32;
            let max_y = coordinates.values().map(|p| p.1).max().unwrap_or(0) as f32;
            let scale = if coordinates.len() > 16 {
                1.
            } else {
                (590. / (max_x - min_x).max(1.))
                    .min(359. / (max_y - min_y).max(1.))
                    .min(1.)
            };
            (Point::new(min_x, min_y), Point::new(232., 100.), scale)
        } else {
            (Point::new(0., 0.), Point::new(0., 0.), 1.)
        };
        Self {
            ids,
            next,
            metadata,
            coordinates,
            scalars: ScalarSettingsMap::new(),
            timeline: AuthoredTimeline::default(),
            presentation: CablePresentationMap::new(),
            origin,
            display_origin,
            scale,
        }
    }
    fn display(&self, id: NodeId) -> Point {
        let (x, y) = self.coordinates[&id];
        Point::new(
            self.display_origin.x + (x as f32 - self.origin.x) * self.scale,
            self.display_origin.y + (y as f32 - self.origin.y) * self.scale,
        )
    }
    fn move_to(&mut self, id: NodeId, p: Point) {
        let x = ((p.x - self.display_origin.x) / self.scale + self.origin.x)
            .round()
            .clamp(0., 8192.) as u32;
        let y = ((p.y - self.display_origin.y) / self.scale + self.origin.y)
            .round()
            .clamp(0., 8192.) as u32;
        self.coordinates.insert(id, (x, y));
    }
}

const MAX_EDITOR_HISTORY: usize = 16;
#[derive(Clone)]
struct LayoutPreview {
    signature: String,
    positions: BTreeMap<NodeId, Point>,
}
#[derive(Clone)]
struct EditorSnapshot {
    rack: Rack,
    positions: BTreeMap<NodeId, Point>,
    portable: PortableIdentity,
    selected: Option<NodeId>,
    input_cursor: u8,
    output_cursor: u8,
    control_cursor: usize,
}
pub struct Editor {
    pub rack: Rack,
    pub positions: BTreeMap<NodeId, Point>,
    pub portable: PortableIdentity,
    pub selected: Option<NodeId>,
    pub pending: Option<Port>,
    pub input_cursor: u8,
    pub output_cursor: u8,
    pub catalog: usize,
    pub catalog_search: bool,
    catalog_query: String,
    catalog_matches: Vec<usize>,
    viewport: Point,
    pub status: String,
    pub dragging: Option<(NodeId, Point)>,
    pub link_stereo: bool,
    pub buffering_rate: u32,
    control_cursor: usize,
    history: VecDeque<EditorSnapshot>,
    future: VecDeque<EditorSnapshot>,
    drag_before: Option<EditorSnapshot>,
    saved_text: Option<String>,
    layout_preview: Option<LayoutPreview>,
}
impl Default for Editor {
    fn default() -> Self {
        let rack = crate::starter_rack();
        let positions: BTreeMap<NodeId, Point> = rack
            .nodes()
            .enumerate()
            .map(|(i, (id, _))| (id, Point::new(260.0 + i as f32 * 185.0, 125.0)))
            .collect();
        let ids = rack.nodes().map(|(id, _)| (id.get(), id)).collect();
        let coordinates = positions
            .iter()
            .map(|(&id, p)| (id, (p.x.round() as u32, p.y.round() as u32)))
            .collect();
        let portable = PortableIdentity::from_positions(
            ids,
            3,
            Metadata {
                name: "Untitled patch".into(),
                tags: vec![],
            },
            coordinates,
        );
        let mut editor = Self {
            rack,
            positions,
            portable,
            selected: None,
            pending: None,
            input_cursor: 0,
            output_cursor: 0,
            catalog: 0,
            catalog_search: false,
            catalog_query: String::new(),
            catalog_matches: (0..ModuleKind::ALL.len()).collect(),
            viewport: Point::new(0., 0.),
            status: "READY - AUDIO OFF".into(),
            dragging: None,
            link_stereo: false,
            buffering_rate: 48000,
            control_cursor: 0,
            history: VecDeque::new(),
            future: VecDeque::new(),
            drag_before: None,
            saved_text: None,
            layout_preview: None,
        };
        editor.mark_clean();
        editor
    }
}
impl Editor {
    pub fn mark_clean(&mut self) {
        self.saved_text = crate::patch_io::encode_editor(self).ok();
    }
    /// A detached, deterministic topological order placed into a bounded grid.
    /// Feedback cycles are intentionally not auto-laid out; their authored
    /// routing and coordinates remain unchanged.
    pub fn preview_layout(&mut self) -> bool {
        self.layout_preview = None;
        let Ok(signature) = crate::patch_io::encode_editor(self) else {
            self.status = "LAYOUT UNAVAILABLE".into();
            return false;
        };
        let mut indegree = self
            .rack
            .nodes()
            .map(|(id, _)| (id, 0usize))
            .collect::<BTreeMap<_, _>>();
        let mut adjacency = BTreeMap::<NodeId, Vec<NodeId>>::new();
        for cable in self.rack.cables() {
            *indegree.get_mut(&cable.destination.node).unwrap() += 1;
            adjacency
                .entry(cable.source.node)
                .or_default()
                .push(cable.destination.node);
        }
        let mut ready = indegree
            .iter()
            .filter(|(_, degree)| **degree == 0)
            .map(|(&id, _)| id)
            .collect::<BTreeSet<_>>();
        let mut positions = BTreeMap::new();
        while let Some(id) = ready.pop_first() {
            let i = positions.len();
            positions.insert(
                id,
                Point::new(242. + (i % 4) as f32 * 185., 115. + (i / 4) as f32 * 115.),
            );
            if let Some(next) = adjacency.get(&id) {
                for target in next {
                    let count = indegree.get_mut(target).unwrap();
                    *count -= 1;
                    if *count == 0 {
                        ready.insert(*target);
                    }
                }
            }
        }
        if positions.len() != indegree.len() {
            self.status = "LAYOUT PREVIEW REQUIRES ACYCLIC GRAPH".into();
            return false;
        }
        self.layout_preview = Some(LayoutPreview {
            signature,
            positions,
        });
        self.status = "LAYOUT PREVIEW - SHIFT+F6 APPLIES".into();
        true
    }
    pub fn apply_layout(&mut self) -> bool {
        let Some(preview) = self.layout_preview.take() else {
            self.status = "PREVIEW LAYOUT WITH F6 FIRST".into();
            return false;
        };
        if crate::patch_io::encode_editor(self).ok().as_deref() != Some(preview.signature.as_str())
        {
            self.status = "LAYOUT REVIEW CHANGED".into();
            return false;
        }
        if preview.positions == self.positions {
            return false;
        }
        self.cancel_pointer();
        let before = self.snapshot();
        self.remember(before);
        self.positions = preview.positions;
        self.portable.origin = Point::new(0., 0.);
        self.portable.display_origin = Point::new(0., 0.);
        self.portable.scale = 1.;
        self.portable.coordinates = self
            .positions
            .iter()
            .map(|(&id, p)| (id, (p.x.round() as u32, p.y.round() as u32)))
            .collect();
        self.viewport = Point::new(0., 0.);
        self.reveal_selected();
        self.status = "LAYOUT APPLIED - AUDIO OFF".into();
        true
    }
    pub fn dirty(&self) -> bool {
        match (
            self.saved_text.as_deref(),
            crate::patch_io::encode_editor(self),
        ) {
            (Some(saved), Ok(current)) => saved != current,
            _ => true,
        }
    }
    fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot {
            rack: self.rack.clone(),
            positions: self.positions.clone(),
            portable: self.portable.clone(),
            selected: self.selected,
            input_cursor: self.input_cursor,
            output_cursor: self.output_cursor,
            control_cursor: self.control_cursor,
        }
    }
    fn remember(&mut self, before: EditorSnapshot) {
        self.layout_preview = None;
        self.future.clear();
        if self.history.len() == MAX_EDITOR_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(before);
    }
    fn restore_snapshot(&mut self, before: EditorSnapshot) {
        self.rack = before.rack;
        self.positions = before.positions;
        self.portable = before.portable;
        self.selected = before.selected;
        self.input_cursor = before.input_cursor;
        self.output_cursor = before.output_cursor;
        self.control_cursor = before.control_cursor;
        self.pending = None;
        self.dragging = None;
        self.drag_before = None;
        self.layout_preview = None;
        self.reveal_selected();
    }
    pub fn undo(&mut self) -> bool {
        self.cancel_pointer();
        let Some(before) = self.history.pop_back() else {
            self.status = "NO EDIT TO UNDO".into();
            return false;
        };
        let current = self.snapshot();
        self.future.push_back(current);
        self.restore_snapshot(before);
        self.status = "PATCH EDIT UNDONE - AUDIO OFF".into();
        true
    }
    pub fn redo(&mut self) -> bool {
        self.cancel_pointer();
        let Some(next) = self.future.pop_back() else {
            self.status = "NO EDIT TO REDO".into();
            return false;
        };
        let current = self.snapshot();
        if self.history.len() == MAX_EDITOR_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(current);
        self.restore_snapshot(next);
        self.status = "PATCH EDIT REDONE - AUDIO OFF".into();
        true
    }
    pub fn from_patch(doc: &ValidatedPatch) -> Result<Self, String> {
        let prepared = doc
            .build_topology(
                MAX_NATIVE_NODES,
                signalweft_patch_format::NATIVE_PORTABLE_FEATURES,
            )
            .map_err(|e| format!("Native patch capability check: {e:?}"))?;
        let scalars = doc.scalar_settings(&prepared.ids).map_err(str::to_owned)?;
        let timeline = doc.timeline();
        let presentation = doc
            .cable_presentation(&prepared.ids)
            .map_err(str::to_owned)?;
        compile_timeline(&prepared.rack, &scalars, &prepared.ids, &timeline, 48000)?;
        let mut portable = PortableIdentity::from_positions(
            prepared.ids,
            doc.next(),
            doc.metadata().clone(),
            prepared.positions,
        );
        portable.scalars = scalars;
        portable.timeline = timeline;
        portable.presentation = presentation;
        let positions = portable
            .coordinates
            .keys()
            .copied()
            .map(|id| (id, portable.display(id)))
            .collect();
        let mut editor = Self {
            rack: prepared.rack,
            positions,
            portable,
            status: "PATCH OPENED - AUDIO OFF".into(),
            ..Self::default()
        };
        editor.mark_clean();
        Ok(editor)
    }
    pub fn compile_plan(&self, rate: u32) -> Result<RenderPlan, String> {
        compile_timeline(
            &self.rack,
            &self.portable.scalars,
            &self.portable.ids,
            &self.portable.timeline,
            rate,
        )
    }
    pub fn choose(&mut self, delta: isize) {
        if self.catalog_matches.is_empty() {
            return;
        }
        let current = self
            .catalog_matches
            .iter()
            .position(|&c| c == self.catalog)
            .unwrap_or(0);
        self.catalog = self.catalog_matches
            [(current as isize + delta).rem_euclid(self.catalog_matches.len() as isize) as usize];
    }
    pub fn catalog_window(&self) -> &[usize] {
        let position = self
            .catalog_matches
            .iter()
            .position(|&c| c == self.catalog)
            .unwrap_or(0);
        let start = position
            .saturating_sub(4)
            .min(self.catalog_matches.len().saturating_sub(9));
        &self.catalog_matches[start..(start + 9).min(self.catalog_matches.len())]
    }
    pub fn edit_catalog_query(&mut self, text: &str, backspace: bool, clear: bool) {
        if clear {
            self.catalog_query.clear();
        } else if backspace {
            self.catalog_query.pop();
        } else {
            for c in text.chars().filter(|c| c.is_ascii_graphic() || *c == ' ') {
                if self.catalog_query.len() < 64 {
                    self.catalog_query.push(c);
                }
            }
        }
        let q = self.catalog_query.to_ascii_lowercase();
        let words = q.split_whitespace().collect::<Vec<_>>();
        self.catalog_matches = ModuleKind::ALL
            .iter()
            .enumerate()
            .filter(|(_, k)| {
                let name = k.descriptor().name.to_ascii_lowercase();
                words.iter().all(|w| name.contains(w))
            })
            .map(|(i, _)| i)
            .collect();
        if !self.catalog_matches.contains(&self.catalog) {
            self.catalog = self.catalog_matches.first().copied().unwrap_or(0);
        }
        self.status = format!("CATALOG {} MATCHES", self.catalog_matches.len());
    }
    pub fn catalog_caption(&self) -> String {
        if self.catalog_query.is_empty() {
            "F3 SEARCH CATALOG".into()
        } else {
            format!(
                "F3 {} ({})",
                self.catalog_query.chars().take(18).collect::<String>(),
                self.catalog_matches.len()
            )
        }
    }
    fn visible_point(&self, id: NodeId) -> Option<Point> {
        let p = self.positions.get(&id)?;
        let screen = Point::new(p.x - self.viewport.x, p.y - self.viewport.y);
        if screen.x < 232. || screen.y < 100. || screen.x > W - CW - 10. || screen.y > 565. - CH {
            None
        } else {
            Some(screen)
        }
    }
    pub fn pan(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let mx = self
            .positions
            .values()
            .map(|p| (p.x - (W - CW - 10.)).max(0.))
            .fold(0., f32::max);
        let my = self
            .positions
            .values()
            .map(|p| (p.y - (565. - CH)).max(0.))
            .fold(0., f32::max);
        self.cancel_pointer();
        self.viewport.x = (self.viewport.x + dx).clamp(0., mx);
        self.viewport.y = (self.viewport.y + dy).clamp(0., my);
    }
    fn reveal_selected(&mut self) {
        let Some(p) = self
            .selected
            .and_then(|id| self.positions.get(&id))
            .copied()
        else {
            return;
        };
        let x = p.x - self.viewport.x;
        let y = p.y - self.viewport.y;
        if x < 232. {
            self.viewport.x = (p.x - 232.).max(0.);
        } else if x > W - CW - 10. {
            self.viewport.x = p.x - (W - CW - 10.);
        }
        if y < 100. {
            self.viewport.y = (p.y - 100.).max(0.);
        } else if y > 565. - CH {
            self.viewport.y = p.y - (565. - CH);
        }
    }
    pub fn add(&mut self) -> bool {
        if self.catalog_matches.is_empty() {
            self.status = "NO MATCHING MODULES".into();
            return false;
        }

        if self.positions.len() >= MAX_NATIVE_NODES || self.portable.next >= 1_000_000_000 {
            self.status = "NATIVE RACK FULL (64 MODULES)".into();
            return false;
        }
        let mut candidate = self.rack.clone();
        let Ok(id) = candidate.add(ModuleKind::ALL[self.catalog]) else {
            return false;
        };
        if compile_timeline(
            &candidate,
            &self.portable.scalars,
            &self.portable.ids,
            &self.portable.timeline,
            48000,
        )
        .is_err()
        {
            self.status = "RESOURCE LIMIT".into();
            return false;
        }
        let free = |p: &Point| {
            self.positions
                .values()
                .all(|q| (q.x - p.x).abs() >= CW || (q.y - p.y).abs() >= CH)
        };
        let point = (0..MAX_NATIVE_NODES + 8)
            .map(|i| {
                Point::new(
                    242.0 + (i % 4) as f32 * 185.0,
                    115.0 + (i / 4) as f32 * 115.0,
                )
            })
            .find(free)
            .or_else(|| {
                (100..=459)
                    .step_by(8)
                    .flat_map(|y| {
                        (232..=822)
                            .step_by(8)
                            .map(move |x| Point::new(x as f32, y as f32))
                    })
                    .find(free)
            });
        let Some(point) = point else {
            self.status = "NO FREE CARD SPACE - MOVE A MODULE FIRST".into();
            return false;
        };
        self.cancel_pointer();
        let before = self.snapshot();
        self.remember(before);
        self.rack = candidate;
        self.positions.insert(id, point);
        self.portable.ids.insert(self.portable.next, id);
        self.portable.next += 1;
        self.portable.move_to(id, point);
        self.selected = Some(id);
        self.reveal_selected();
        self.control_cursor = 0;
        self.input_cursor = 0;
        self.output_cursor = 0;
        self.status = "MODULE ADDED".into();
        true
    }
    pub fn remove_selected(&mut self) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        self.cancel_pointer();
        let before = self.snapshot();
        if self.rack.remove(id).is_err() {
            return false;
        }
        self.remember(before);
        self.positions.remove(&id);
        self.portable.coordinates.remove(&id);
        self.portable.scalars.remove(&id);
        self.portable
            .presentation
            .retain(|c, _| c.source.node != id && c.destination.node != id);
        if let Some((&authored, _)) = self
            .portable
            .ids
            .iter()
            .find(|(_, runtime)| **runtime == id)
        {
            self.portable.timeline.remove_target(authored);
        }
        self.portable.ids.retain(|_, runtime| *runtime != id);
        self.selected = None;
        self.control_cursor = 0;
        self.input_cursor = 0;
        self.output_cursor = 0;
        self.pending = None;
        self.dragging = None;
        self.status = "MODULE REMOVED".into();
        true
    }
    pub fn cycle(&mut self, reverse: bool) {
        let mut ids = self.positions.keys().copied();
        self.selected = if reverse {
            self.selected
                .and_then(|s| ids.rev().find(|&id| id < s))
                .or_else(|| self.positions.keys().next_back().copied())
        } else {
            self.selected
                .and_then(|s| ids.find(|&id| id > s))
                .or_else(|| self.positions.keys().next().copied())
        };
        self.selection_changed();
    }
    pub fn select_edge(&mut self, last: bool) {
        self.selected = if last {
            self.positions.keys().next_back().copied()
        } else {
            self.positions.keys().next().copied()
        };
        self.selection_changed();
    }
    fn selection_changed(&mut self) {
        self.control_cursor = 0;
        self.input_cursor = 0;
        self.output_cursor = 0;
        self.reveal_selected();
        self.status = self.focus_description();
    }
    pub fn selected_control(
        &self,
    ) -> Option<(NodeId, signalweft_patch_format::NativeControl, f64)> {
        let id = self.selected?;
        let controls = signalweft_patch_format::native_controls(self.rack.kind(id)?);
        let control = *controls.get(self.control_cursor)?;
        let value = self
            .portable
            .scalars
            .get(&id)
            .and_then(|set| {
                set.controls
                    .as_ref()
                    .and_then(|m| m.get(&control.id).copied())
                    .or(if control.id == 0 { set.hz } else { None })
            })
            .unwrap_or(control.default);
        Some((id, control, value))
    }
    pub fn cycle_control(&mut self) {
        let count = self
            .selected
            .and_then(|id| self.rack.kind(id))
            .map_or(0, |kind| {
                signalweft_patch_format::native_controls(kind).len()
            });
        if count == 0 {
            self.status = "NO EDITABLE CONTROLS FOR SELECTED MODULE".into();
            return;
        }
        self.control_cursor = (self.control_cursor + 1) % count;
        self.status = self.control_description();
    }
    /// Called by the stopped-only keyboard handler. Candidate compile is
    /// transactional; unsupported or macro-owned values stay untouched.
    pub fn adjust_control(&mut self, steps: i32, reset: bool) -> bool {
        let Some((id, control, current)) = self.selected_control() else {
            self.status = "NO EDITABLE CONTROL".into();
            return false;
        };
        let authored = self
            .portable
            .ids
            .iter()
            .find(|(_, runtime)| **runtime == id)
            .map(|(&id, _)| id);
        if authored.is_some_and(|id| {
            self.portable.timeline.macros.iter().any(|bank| {
                bank.mappings
                    .iter()
                    .any(|m| m.id == id && m.parameter == control.id)
            })
        }) {
            self.status = "CONTROL OWNED BY MACRO".into();
            return false;
        }
        if control.id == 345
            && self
                .portable
                .scalars
                .get(&id)
                .is_some_and(|s| s.tuning.is_some())
        {
            self.status = "AUTHORED SCALE OVERRIDES EQUAL DIVISIONS".into();
            return false;
        }
        let raw = if reset {
            control.default
        } else {
            (current + f64::from(steps) * control.step).clamp(control.min, control.max)
        };
        let value = (control.min + ((raw - control.min) / control.step).round() * control.step)
            .clamp(control.min, control.max);
        let Ok(value) = format!("{value:.8}").parse::<f64>() else {
            return false;
        };
        if value == current {
            return false;
        }
        let mut candidate = self.portable.scalars.clone();
        candidate
            .entry(id)
            .or_default()
            .controls
            .get_or_insert_with(BTreeMap::new)
            .insert(control.id, value);
        if compile_timeline(
            &self.rack,
            &candidate,
            &self.portable.ids,
            &self.portable.timeline,
            48000,
        )
        .is_err()
        {
            self.status = "CONTROL CHANGE REJECTED".into();
            return false;
        }
        self.cancel_pointer();
        let before = self.snapshot();
        self.remember(before);
        self.portable.scalars = candidate;
        self.status = self.control_description();
        true
    }
    pub fn control_description(&self) -> String {
        if let Some((_id, control, value)) = self.selected_control() {
            format!("U +/- 0 {} {:.2}", control.label, value)
        } else {
            "U CTRL - SELECT SUPPORTED MODULE".into()
        }
    }
    pub fn cycle_buffering_rate(&mut self) {
        self.buffering_rate = match self.buffering_rate {
            44100 => 48000,
            48000 => 96000,
            _ => 44100,
        };
        self.inspect_buffering(self.buffering_rate);
    }
    /// Stopped-only declared buffering at a reference rate, not device latency.
    pub fn inspect_timeline(&mut self) {
        let timeline = &self.portable.timeline;
        let author = self.selected.and_then(|id| {
            self.portable
                .ids
                .iter()
                .find(|(_, runtime)| **runtime == id)
                .map(|(&id, _)| id)
        });
        let events = timeline.midi.as_deref().unwrap_or(&[]);
        let mut count = 0;
        let mut earliest = None::<u64>;
        let mut latest = None::<u64>;
        for event in events
            .iter()
            .filter(|event| author.is_none_or(|id| event.id == id))
        {
            let Ok(frame) = event.reference_frame(self.buffering_rate) else {
                self.status = "TIMELINE TIME UNAVAILABLE".into();
                return;
            };
            count += 1;
            earliest = Some(earliest.map_or(frame, |a| a.min(frame)));
            latest = Some(latest.map_or(frame, |a| a.max(frame)));
        }
        let tempo = timeline.transport.as_ref().map_or(120., |t| t.bpm);
        let changes = timeline.transport.as_ref().map_or(0, |t| t.changes.len());
        let target = author.map_or("ALL".into(), |id| format!("#{id}"));
        let range = earliest
            .zip(latest)
            .map_or("NONE".into(), |(a, b)| format!("{a}-{b}"));
        self.status = format!(
            "{target} MIDI {count}/{} F {range} AT {} HZ T {:.0}/{changes} A {}",
            events.len(),
            self.buffering_rate,
            tempo,
            timeline.automation.len()
        );
    }
    pub fn inspect_buffering(&mut self, rate: u32) {
        use signalweft_dsp::plan::DeclaredPathLatency::{Disconnected, Known, Unknown};
        let Some(id) = self.selected else {
            self.status = "SELECT A MODULE TO INSPECT".into();
            return;
        };
        let Ok(plan) = self.compile_plan(rate) else {
            self.status = "BUFFERING UNAVAILABLE".into();
            return;
        };
        self.status = match plan.declared_path_latency(id) {
            Some(Known { earliest, latest }) => {
                format!("DECLARED {earliest}-{latest} FRAMES AT {rate} HZ")
            }
            Some(Unknown) => "DECLARED BUFFERING UNKNOWN".into(),
            Some(Disconnected) => "NO CONNECTED AUDIO PATH".into(),
            None => "BUFFERING UNAVAILABLE".into(),
        };
    }
    pub fn focus_description(&self) -> String {
        let Some(id) = self.selected else {
            return "No module selected".into();
        };
        let Some(kind) = self.rack.kind(id) else {
            return "No module selected".into();
        };
        let d = kind.descriptor();
        let input = if d.inputs == 0 {
            "no inputs".into()
        } else {
            format!("input {} of {}", self.input_cursor + 1, d.inputs)
        };
        let output = if d.outputs == 0 {
            "no outputs".into()
        } else {
            format!("output {} of {}", self.output_cursor + 1, d.outputs)
        };
        let pending = self.pending.map_or(String::new(), |p| {
            format!("; pending module {} output {}", p.node.get(), p.index + 1)
        });
        format!("#{} {}: {input}, {output}{pending}", id.get(), d.name)
    }
    /// Cycle any valid socket without a pointer. Both cursors reset on selecting a module.
    pub fn cycle_socket(&mut self, output: bool) {
        let Some(kind) = self.selected.and_then(|id| self.rack.kind(id)) else {
            return;
        };
        let d = kind.descriptor();
        let (cursor, count, label) = if output {
            (&mut self.output_cursor, d.outputs, "OUTPUT")
        } else {
            (&mut self.input_cursor, d.inputs, "INPUT")
        };
        if count == 0 {
            self.status = format!("NO {label} SOCKETS");
            return;
        }
        *cursor = (*cursor + 1) % count;
        self.status = format!("{label} {} OF {count}", *cursor + 1);
    }
    pub fn cancel_pending(&mut self) {
        self.pending = None;
        self.status = "CABLE SELECTION CLEARED".into();
    }
    pub fn move_selected(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let Some(id) = self.selected else {
            return;
        };
        let Some(&old) = self.positions.get(&id) else {
            return;
        };
        let next = Point::new(
            (old.x + dx).clamp(232. + self.viewport.x, W - CW - 10. + self.viewport.x),
            (old.y + dy).clamp(100. + self.viewport.y, 565. - CH + self.viewport.y),
        );
        if next != old {
            self.cancel_pointer();
            let before = self.snapshot();
            self.remember(before);
            self.positions.insert(id, next);
            self.portable.move_to(id, next);
        }
    }
    pub fn port(&self, id: NodeId, index: u8, output: bool) -> Option<Point> {
        let p = self.positions.get(&id)?;
        let descriptor = self.rack.kind(id)?.descriptor();
        if index
            >= if output {
                descriptor.outputs
            } else {
                descriptor.inputs
            }
        {
            return None;
        }
        Some(Point::new(
            if output {
                p.x + CW - 8.0 - self.viewport.x
            } else {
                p.x + 8.0 - self.viewport.x
            },
            p.y + 45.0 + f32::from(index) * 15.0 - self.viewport.y,
        ))
    }
    pub fn connect(&mut self, target: Port) -> bool {
        let Some(source) = self.pending else {
            return false;
        };
        let mut candidate = self.rack.clone();
        let paired = self.link_stereo
            && source.index == target.index
            && source.index < 2
            && candidate
                .kind(source.node)
                .is_some_and(ModuleKind::stereo_outputs)
            && candidate
                .kind(target.node)
                .is_some_and(ModuleKind::stereo_inputs);
        let edges = if paired {
            (0..2)
                .map(|i| {
                    (
                        Cable {
                            source: Port {
                                node: source.node,
                                index: i,
                            },
                            destination: Port {
                                node: target.node,
                                index: i,
                            },
                        },
                        1.,
                    )
                })
                .filter(|(edge, _)| !candidate.cables().any(|existing| existing == *edge))
                .collect::<Vec<_>>()
        } else {
            vec![(
                Cable {
                    source,
                    destination: target,
                },
                1.,
            )]
        };
        if edges.is_empty()
            || candidate.connect_batch(&edges).is_err()
            || compile_timeline(
                &candidate,
                &self.portable.scalars,
                &self.portable.ids,
                &self.portable.timeline,
                48000,
            )
            .is_err()
        {
            self.status = "CONNECTION REJECTED".into();
            return false;
        }
        self.cancel_pointer();
        let before = self.snapshot();
        self.remember(before);
        self.rack = candidate;
        self.pending = None;
        self.status = if edges.len() == 2 {
            "STEREO PAIR CONNECTED"
        } else {
            "CABLE CONNECTED"
        }
        .into();
        true
    }
    pub fn connect_key(&mut self) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        if self.pending.is_some() {
            if self.port(id, self.input_cursor, false).is_none() {
                self.status = "NO INPUT SOCKETS".into();
                return false;
            }
            self.connect(Port {
                node: id,
                index: self.input_cursor,
            })
        } else if self.port(id, self.output_cursor, true).is_some() {
            self.pending = Some(Port {
                node: id,
                index: self.output_cursor,
            });
            self.status = format!(
                "OUTPUT {} SELECTED - TAB TO DESTINATION",
                self.output_cursor + 1
            );
            false
        } else {
            self.status = "NO OUTPUT SOCKETS".into();
            false
        }
    }
    pub fn disconnect_selected(&mut self) -> bool {
        let Some(id) = self.selected else {
            return false;
        };
        let cable = self
            .rack
            .cables()
            .find(|c| c.destination.node == id && c.destination.index == self.input_cursor);
        self.cancel_pointer();
        let before = self.snapshot();
        if let Some(cable) = cable
            && self.rack.disconnect(cable).is_ok()
        {
            self.remember(before);
            self.portable.presentation.remove(&cable);
            self.status = "CABLE REMOVED".into();
            return true;
        }
        false
    }
    pub fn toggle_stereo_link(&mut self) {
        self.link_stereo = !self.link_stereo;
        self.status = if self.link_stereo {
            "STEREO LINK ON"
        } else {
            "STEREO LINK OFF"
        }
        .into();
    }
    pub fn cancel_pointer(&mut self) {
        self.dragging = None;
        if let Some(before) = self.drag_before.take()
            && before.positions != self.positions
        {
            self.remember(before);
        }
    }
    pub fn press(&mut self, p: Point) -> bool {
        self.cancel_pointer();
        if !p.x.is_finite() || !p.y.is_finite() {
            return false;
        }
        if (23.0..=209.0).contains(&p.x) && (140.0..509.0).contains(&p.y) {
            let row = ((p.y - 140.0) / 41.0) as usize;
            if let Some(&code) = self.catalog_window().get(row) {
                self.catalog = code;
            }
            return false;
        }

        for &id in self.positions.keys().rev() {
            let Some(origin) = self.visible_point(id) else {
                continue;
            };
            if p.x < origin.x || p.x > origin.x + CW || p.y < origin.y || p.y > origin.y + CH {
                continue;
            }
            if self.selected != Some(id) {
                self.control_cursor = 0;
                self.input_cursor = 0;
                self.output_cursor = 0;
            }
            self.selected = Some(id);
            let descriptor = self.rack.kind(id).unwrap().descriptor();
            for i in 0..descriptor.outputs {
                let q = self.port(id, i, true).unwrap();
                if (p.x - q.x).abs() <= 10.0 && (p.y - q.y).abs() <= 7.0 {
                    self.output_cursor = i;
                    self.pending = Some(Port { node: id, index: i });
                    self.status = "SELECT INPUT SOCKET".into();
                    return false;
                }
            }
            for i in 0..descriptor.inputs {
                let q = self.port(id, i, false).unwrap();
                if (p.x - q.x).abs() <= 10.0 && (p.y - q.y).abs() <= 7.0 {
                    self.input_cursor = i;
                    return self.connect(Port { node: id, index: i });
                }
            }
            self.drag_before = Some(self.snapshot());
            self.dragging = Some((id, Point::new(p.x - origin.x, p.y - origin.y)));
            return false;
        }
        self.selected = None;
        false
    }
    pub fn drag(&mut self, p: Point) -> bool {
        if !p.x.is_finite() || !p.y.is_finite() {
            self.cancel_pointer();
            return false;
        }
        let Some((id, offset)) = self.dragging else {
            return false;
        };
        if let Some(origin) = self.positions.get_mut(&id) {
            let old = *origin;
            origin.x = (p.x - offset.x + self.viewport.x)
                .clamp(232. + self.viewport.x, W - CW - 10. + self.viewport.x);
            origin.y = (p.y - offset.y + self.viewport.y)
                .clamp(100. + self.viewport.y, 565. - CH + self.viewport.y);
            if *origin != old {
                self.portable.move_to(id, *origin);
            }
            true
        } else {
            false
        }
    }
}
const BG: [f32; 3] = [0.045, 0.065, 0.075];
const BAR: [f32; 3] = [0.08, 0.13, 0.14];
const CARD: [f32; 3] = [0.17, 0.24, 0.24];
const GREEN: [f32; 3] = [0.34, 0.82, 0.64];
const GOLD: [f32; 3] = [0.85, 0.73, 0.42];
const TEXT: [f32; 3] = [0.75, 0.85, 0.81];
pub const MESH_CAPACITY: u64 = 4 * 1024 * 1024;
pub struct Mesh {
    pub bytes: Vec<u8>,
}
impl Mesh {
    pub fn new() -> Self {
        Self {
            bytes: Vec::with_capacity(256 * 1024),
        }
    }
    fn vertex(&mut self, p: Point, color: [f32; 3]) {
        for value in [
            p.x / W * 2.0 - 1.0,
            1.0 - p.y / H * 2.0,
            color[0],
            color[1],
            color[2],
        ] {
            self.bytes.extend_from_slice(&value.to_ne_bytes());
        }
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 3]) {
        let a = Point::new(x, y);
        let b = Point::new(x + w, y);
        let c = Point::new(x + w, y + h);
        let d = Point::new(x, y + h);
        for p in [a, b, c, a, c, d] {
            self.vertex(p, color);
        }
    }
    fn line(&mut self, a: Point, b: Point, color: [f32; 3]) {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let length = (dx * dx + dy * dy).sqrt().max(1.0);
        let ox = -dy / length * 2.0;
        let oy = dx / length * 2.0;
        let x = Point::new(a.x + ox, a.y + oy);
        let y = Point::new(a.x - ox, a.y - oy);
        let z = Point::new(b.x - ox, b.y - oy);
        let w = Point::new(b.x + ox, b.y + oy);
        for p in [x, y, z, x, z, w] {
            self.vertex(p, color);
        }
    }
    fn text(&mut self, x: f32, y: f32, s: &str, scale: f32, color: [f32; 3]) {
        for (i, ch) in s.chars().enumerate() {
            let glyph = glyph(ch.to_ascii_uppercase());
            for (row, bits) in glyph.into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        self.rect(
                            x + (i * 6 + col) as f32 * scale,
                            y + row as f32 * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
        }
    }
    pub fn build(
        &mut self,
        editor: &Editor,
        audio: bool,
        meter: Option<signalweft_dsp::meter::MeterReading>,
    ) {
        self.bytes.clear();
        self.rect(0., 0., W, H, BG);
        self.rect(0., 0., W, 88., BAR);
        self.rect(12., 100., 208., 465., BAR);
        self.text(18., 15., "SIGNALWEFT", 3., GREEN);
        self.text(
            18.,
            47.,
            "SPACE AUDIO   M MIDI   P PORT   N INPUT   V LISTEN   B BUFFER   J RATE   K PATH   ESC CLOSE",
            1.5,
            TEXT,
        );
        self.text(
            780.,
            18.,
            if audio { "AUDIO ON" } else { "AUDIO OFF" },
            2.,
            if audio { GOLD } else { GREEN },
        );
        if let Some(m) = meter {
            for i in 0..2 {
                let y = 16.0 + i as f32 * 22.0;
                self.text(518., y + 2., if i == 0 { "L" } else { "R" }, 1.3, TEXT);
                self.rect(532., y, 110., 12., BG);
                self.rect(
                    532.,
                    y,
                    m.peak[i].clamp(0.0, 1.0) as f32 * 110.,
                    12.,
                    if m.clipped[i] > 0 {
                        [0.9, 0.26, 0.24]
                    } else {
                        GREEN
                    },
                );
                self.rect(
                    532.,
                    y + 9.,
                    m.rms[i].clamp(0.0, 1.0) as f32 * 110.,
                    3.,
                    GOLD,
                );
                self.text(
                    649.,
                    y + 2.,
                    &format!("P {:.2} C {}", m.peak[i], m.clipped[i].min(9999)),
                    1.0,
                    TEXT,
                );
            }
        }
        self.text(25., 116., &editor.catalog_caption(), 1.2, GREEN);
        for (row, &i) in editor.catalog_window().iter().enumerate() {
            let y = 140. + row as f32 * 41.;
            self.rect(
                23.,
                y,
                186.,
                34.,
                if i == editor.catalog { CARD } else { BG },
            );
            self.text(
                29.,
                y + 12.,
                ModuleKind::ALL[i].descriptor().name,
                1.,
                if i == editor.catalog { GREEN } else { TEXT },
            );
        }
        self.text(25., 525., "[ ] CATALOG    A ADD", 1.4, TEXT);
        for &id in editor.positions.keys() {
            let Some(p) = editor.visible_point(id) else {
                continue;
            };
            let kind = editor.rack.kind(id).unwrap();
            let d = kind.descriptor();
            if editor.selected == Some(id) {
                self.rect(p.x - 2., p.y - 2., CW + 4., CH + 4., GREEN);
            }
            self.rect(p.x, p.y, CW, CH, CARD);
            self.rect(p.x, p.y, CW, 28., BAR);
            self.text(p.x + 5., p.y + 6., d.name, 1., TEXT);
            self.text(p.x + 5., p.y + 18., &format!("#{}", id.get()), 1., GREEN);
            for (output, count) in [(false, d.inputs), (true, d.outputs)] {
                for i in 0..count {
                    let q = editor.port(id, i, output).unwrap();
                    let active = editor.pending == Some(Port { node: id, index: i }) && output;
                    let focused = editor.selected == Some(id)
                        && i == if output {
                            editor.output_cursor
                        } else {
                            editor.input_cursor
                        };
                    if focused {
                        self.rect(q.x - 8., q.y - 8., 16., 16., GREEN);
                    }
                    self.rect(
                        q.x - 5.,
                        q.y - 5.,
                        10.,
                        10.,
                        if active { GREEN } else { GOLD },
                    );
                    self.text(
                        q.x + if output { -20. } else { 9. },
                        q.y - 3.,
                        &(i + 1).to_string(),
                        1.,
                        TEXT,
                    );
                }
            }
        }
        for cable in editor.rack.cables() {
            if editor.visible_point(cable.source.node).is_none()
                || editor.visible_point(cable.destination.node).is_none()
            {
                continue;
            }
            if let (Some(a), Some(b)) = (
                editor.port(cable.source.node, cable.source.index, true),
                editor.port(cable.destination.node, cable.destination.index, false),
            ) {
                self.line(a, b, GOLD);
            }
        }
        if let Some(preview) = &editor.layout_preview {
            for p in preview.positions.values() {
                let x = p.x - editor.viewport.x;
                let y = p.y - editor.viewport.y;
                if x < 232. || y < 100. || x > W - CW - 10. || y > 565. - CH {
                    continue;
                }
                self.rect(x, y, CW, 2., GOLD);
                self.rect(x, y + CH - 2., CW, 2., GOLD);
                self.rect(x, y, 2., CH, GOLD);
                self.rect(x + CW - 2., y, 2., CH, GOLD);
            }
        }
        self.rect(0., 574., W, 76., BAR);
        self.text(15., 588., &editor.status, 1.6, GREEN);
        self.text(585., 634., &editor.control_description(), 1.25, GREEN);
        self.text(
            15.,
            612.,
            "TAB / SHIFT TAB SELECT  HOME END  ARROWS MOVE  I INPUT  O OUTPUT  C CONNECT  X CANCEL",
            1.4,
            TEXT,
        );
        self.text(
            15.,
            634.,
            if editor.link_stereo {
                "DEL REMOVE   BACKSPACE DISCONNECT   L STEREO LINK ON"
            } else {
                "DEL REMOVE   BACKSPACE DISCONNECT   L STEREO LINK OFF"
            },
            1.4,
            TEXT,
        );
    }
}
// Original simple block lettering, with ASCII case normalization.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 14],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [31, 4, 4, 4, 4, 4, 31],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '#' => [10, 31, 10, 10, 31, 10, 0],
        ':' => [0, 4, 4, 0, 4, 4, 0],
        '[' => [14, 8, 8, 8, 8, 8, 14],
        ']' => [14, 2, 2, 2, 2, 2, 14],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '.' => [0, 0, 0, 0, 0, 4, 4],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        _ => [0; 7],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_editor_mutates_real_graph_and_rejects_cycle() {
        let mut e = Editor::default();
        assert!(e.add());
        let added = e.selected.unwrap();
        e.pending = Some(Port {
            node: added,
            index: 0,
        });
        let output = e
            .rack
            .nodes()
            .find(|(_, k)| *k == ModuleKind::StereoOutput)
            .unwrap()
            .0;
        assert!(!e.connect(Port {
            node: added,
            index: 0
        }));
        assert!(e.connect(Port {
            node: output,
            index: 0
        }));
        assert_eq!(e.rack.cables().count(), 3);
        let before = e.positions[&added];
        e.move_selected(7., 14.);
        assert_ne!(e.positions[&added], before);
        let mut mesh = Mesh::new();
        mesh.build(&e, false, None);
        assert!(!mesh.bytes.is_empty());
        assert!(mesh.bytes.len() as u64 <= MESH_CAPACITY);
        assert!(e.remove_selected());
        assert_eq!(e.rack.cables().count(), 2);
    }
}

#[cfg(test)]
mod pointer_tests {
    use super::*;
    #[test]
    fn paired_stereo_connections_complete_missing_edge_and_reject_cycle_atomically() {
        let mut e = Editor {
            catalog: ModuleKind::ALL
                .iter()
                .position(|k| *k == ModuleKind::StereoWidth)
                .unwrap(),
            ..Editor::default()
        };
        assert!(e.add());
        let a = e.selected.unwrap();
        assert!(e.add());
        let b = e.selected.unwrap();
        e.press(e.port(a, 0, true).unwrap());
        assert!(e.press(e.port(b, 0, false).unwrap()));
        e.toggle_stereo_link();
        e.press(e.port(a, 0, true).unwrap());
        assert!(e.press(e.port(b, 0, false).unwrap()));
        let before = e.rack.cables().collect::<Vec<_>>();
        assert_eq!(before.len(), 4);
        assert!(before.iter().any(|c| c.source.node == a
            && c.source.index == 1
            && c.destination.node == b
            && c.destination.index == 1));
        e.press(e.port(b, 1, true).unwrap());
        assert!(!e.press(e.port(a, 1, false).unwrap()));
        assert_eq!(e.rack.cables().collect::<Vec<_>>(), before);
        e.cancel_pending();
        e.press(e.port(a, 0, true).unwrap());
        assert!(!e.press(e.port(b, 0, false).unwrap()));
        assert_eq!(e.rack.cables().collect::<Vec<_>>(), before);
    }
    #[test]
    fn drag_cancels_on_release_or_invalid_coordinate_and_preserves_graph() {
        let mut e = Editor::default();
        let id = e.rack.nodes().next().unwrap().0;
        let p = e.positions[&id];
        let before = e.rack.cables().collect::<Vec<_>>();
        e.press(Point::new(p.x + 25., p.y + 12.));
        assert!(e.drag(Point::new(-100., 2000.)));
        assert_eq!(e.positions[&id], Point::new(232., 565. - CH));
        e.cancel_pointer();
        assert!(!e.drag(Point::new(500., 200.)));
        let p = e.positions[&id];
        e.press(Point::new(p.x + 25., p.y + 12.));
        assert!(!e.drag(Point::new(f32::NAN, 0.)));
        assert_eq!(e.positions[&id], p);
        assert!(e.dragging.is_none());
        assert_eq!(e.rack.cables().collect::<Vec<_>>(), before);
    }
    #[test]
    fn pointer_ports_drag_and_catalog_target_actual_graph() {
        let mut e = Editor::default();
        assert!(!e.press(Point::new(30., 145.)));
        assert_eq!(e.catalog, 0);
        e.choose(1);
        assert!(e.add());
        let id = e.selected.unwrap();
        let start = e.positions[&id];
        e.press(Point::new(start.x + 40., start.y + 12.));
        assert!(e.drag(Point::new(start.x + 75., start.y + 33.)));
        e.dragging = None;
        assert_ne!(start, e.positions[&id]);
        let out = e
            .rack
            .nodes()
            .find(|(_, k)| *k == ModuleKind::StereoOutput)
            .unwrap()
            .0;
        assert!(!e.press(e.port(id, 0, true).unwrap()));
        assert!(e.press(e.port(out, 0, false).unwrap()));
        assert_eq!(e.rack.cables().count(), 3);
    }
}

#[cfg(test)]
mod keyboard_socket_tests {
    use super::*;
    #[test]
    fn reverse_and_edge_selection_wrap_and_describe_actual_ports_and_pending_cable() {
        let mut e = Editor::default();
        e.cycle(true);
        let last = e.selected.unwrap();
        assert!(
            e.focus_description()
                .contains("Stereo monitor: input 1 of 2, no outputs")
        );
        e.cycle_socket(false);
        assert!(e.focus_description().contains("input 2 of 2"));
        e.cycle(true);
        let first = e.selected.unwrap();
        assert_ne!(first, last);
        assert!(
            e.focus_description()
                .contains("input 1 of 3, output 1 of 1")
        );
        e.connect_key();
        e.select_edge(true);
        assert_eq!(e.selected, Some(last));
        assert!(
            e.focus_description()
                .contains(&format!("pending module {} output 1", first.get()))
        );
        e.cancel_pending();
        assert!(!e.focus_description().contains("pending"));
        e.cycle(false);
        assert_eq!(e.selected, Some(first));
        e.select_edge(true);
        assert_eq!(e.selected, Some(last));
        e.remove_selected();
        e.select_edge(false);
        assert_eq!(e.selected, Some(first));
        e.remove_selected();
        e.cycle(true);
        e.select_edge(true);
        assert_eq!(e.focus_description(), "No module selected");
    }
    #[test]
    fn keyboard_can_connect_second_stereo_ports_and_cancel() {
        let mut e = Editor {
            catalog: ModuleKind::ALL
                .iter()
                .position(|k| *k == ModuleKind::StereoWidth)
                .unwrap(),
            ..Editor::default()
        };
        assert!(e.add());
        let width = e.selected.unwrap();
        e.cycle_socket(true);
        assert_eq!(e.output_cursor, 1);
        assert!(!e.connect_key());
        assert_eq!(
            e.pending,
            Some(Port {
                node: width,
                index: 1
            })
        );
        e.cycle(false);
        e.cycle(false);
        let dest = e.selected.unwrap();
        assert_eq!(e.rack.kind(dest), Some(ModuleKind::StereoOutput));
        e.cycle_socket(false);
        assert_eq!(e.input_cursor, 1);
        assert!(e.connect_key());
        assert!(e.rack.cables().any(|c| c.source
            == Port {
                node: width,
                index: 1
            }
            && c.destination
                == Port {
                    node: dest,
                    index: 1
                }));
        // Remove one cable from the chosen input, without touching input zero.
        let left_before = e
            .rack
            .cables()
            .filter(|c| {
                c.destination
                    == Port {
                        node: dest,
                        index: 0,
                    }
            })
            .count();
        assert!(e.disconnect_selected());
        assert_eq!(
            e.rack
                .cables()
                .filter(|c| c.destination
                    == Port {
                        node: dest,
                        index: 0
                    })
                .count(),
            left_before
        );
        e.cycle(false);
        assert!(!e.connect_key());
        assert!(e.pending.is_some());
        e.cancel_pending();
        assert!(e.pending.is_none());
        assert!(e.port(dest, 2, false).is_none());
    }
}

#[cfg(test)]
mod buffering_tests {
    use super::*;
    #[test]
    fn stopped_native_inspector_uses_shared_known_disconnected_and_unknown_path_rules() {
        let mut e = Editor::default();
        e.inspect_buffering(48000);
        assert_eq!(e.status, "SELECT A MODULE TO INSPECT");
        let sink = e
            .rack
            .nodes()
            .find(|(_, kind)| *kind == ModuleKind::StereoOutput)
            .unwrap()
            .0;
        e.selected = Some(sink);
        e.inspect_buffering(48000);
        assert_eq!(e.status, "DECLARED 0-0 FRAMES AT 48000 HZ");
        e.inspect_buffering(0);
        assert_eq!(e.status, "BUFFERING UNAVAILABLE");
        let band = e.rack.add(ModuleKind::StereoSpectralBand).unwrap();
        e.selected = Some(band);
        e.inspect_buffering(48000);
        assert_eq!(e.status, "NO CONNECTED AUDIO PATH");
        let source = e
            .rack
            .nodes()
            .find(|(_, kind)| *kind == ModuleKind::Sine)
            .unwrap()
            .0;
        e.rack
            .connect(Cable {
                source: Port {
                    node: source,
                    index: 0,
                },
                destination: Port {
                    node: band,
                    index: 0,
                },
            })
            .unwrap();
        e.inspect_buffering(48000);
        assert_eq!(e.status, "DECLARED 1024-1024 FRAMES AT 48000 HZ");
        let delay = e.rack.add(ModuleKind::Delay).unwrap();
        e.selected = Some(delay);
        e.inspect_buffering(48000);
        assert_eq!(e.status, "DECLARED BUFFERING UNKNOWN");
        e.selected = NodeId::from_raw(u32::MAX);
        e.inspect_buffering(48000);
        assert_eq!(e.status, "BUFFERING UNAVAILABLE");
    }
}

#[cfg(test)]
mod reference_rate_tests {
    use super::*;
    #[test]
    fn native_rate_cycle_is_reference_only_and_uses_real_limiter_rounding() {
        let mut e = Editor::default();
        let source = e
            .rack
            .nodes()
            .find(|(_, kind)| *kind == ModuleKind::Sine)
            .unwrap()
            .0;
        let limiter = e.rack.add(ModuleKind::Limiter).unwrap();
        e.rack
            .connect(Cable {
                source: Port {
                    node: source,
                    index: 0,
                },
                destination: Port {
                    node: limiter,
                    index: 0,
                },
            })
            .unwrap();
        e.selected = Some(limiter);
        let cables = e.rack.cables().collect::<Vec<_>>();
        assert_eq!(e.buffering_rate, 48000);
        e.inspect_buffering(e.buffering_rate);
        assert_eq!(e.status, "DECLARED 240-240 FRAMES AT 48000 HZ");
        for (rate, frames) in [(96000, 480), (44100, 221), (48000, 240)] {
            e.cycle_buffering_rate();
            assert_eq!(e.buffering_rate, rate);
            assert_eq!(
                e.status,
                format!("DECLARED {frames}-{frames} FRAMES AT {rate} HZ")
            );
        }
        assert_eq!(e.rack.cables().collect::<Vec<_>>(), cables);
    }
}

#[cfg(test)]
mod portable_editor_tests {
    use super::*;
    #[test]
    fn imported_topology_fits_without_rewriting_original_coordinates_or_ids() {
        let code = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::Sine)
            .unwrap();
        let sink = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::StereoOutput)
            .unwrap();
        let source = serde_json::json!({"schema":"signalweft.patch","version":1,"metadata":{"name":"Numeric","tags":[]},"patch":{"next":99,"nodes":[{"id":14,"code":code,"x":0,"y":0},{"id":8,"code":sink,"x":8192,"y":8192}],"cables":[{"from":14,"out":0,"to":8,"in":0,"gain":-0.5}],"macros":[{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]},{"value":0,"mappings":[]}],"automation":[]}});
        let doc = signalweft_patch_format::decode(&source.to_string()).unwrap();
        let mut e = Editor::from_patch(&doc).unwrap();
        let a = e.portable.ids[&14];
        let b = e.portable.ids[&8];
        assert_eq!(e.portable.coordinates[&a], (0, 0));
        assert_eq!(e.portable.coordinates[&b], (8192, 8192));
        assert!(
            e.positions
                .values()
                .all(|p| (232.0..=822.).contains(&p.x) && (100.0..=459.).contains(&p.y))
        );
        e.selected = Some(a);
        e.move_selected(8., 0.);
        assert!(e.portable.coordinates[&a].0 > 0);
        assert_eq!(e.portable.coordinates[&b], (8192, 8192));
        assert!(e.remove_selected());
        assert!(!e.portable.ids.contains_key(&14));
        assert!(e.add());
        assert!(e.portable.ids.contains_key(&99));
        assert_eq!(e.portable.next, 100);
    }
}

#[cfg(test)]
mod native_control_inspector_tests {
    use super::*;
    #[test]
    fn native_selected_control_has_stable_bounds_and_authored_value() {
        let mut e = Editor::default();
        e.selected = Some(e.portable.ids[&1]);
        let (id, control, value) = e.selected_control().unwrap();
        assert_eq!(control.id, 0);
        assert_eq!(value, 220.);
        e.portable.scalars.insert(
            id,
            signalweft_patch_format::ScalarSettings {
                hz: Some(330.),
                ..Default::default()
            },
        );
        assert_eq!(e.selected_control().unwrap().2, 330.);
        e.portable.scalars.get_mut(&id).unwrap().controls = Some(BTreeMap::from([(0, 660.)]));
        assert_eq!(e.selected_control().unwrap().2, 660.);
        assert!(e.control_description().contains("660.00"));
        e.select_edge(true);
        assert!(e.selected_control().is_none());
    }
}

#[cfg(test)]
mod native_control_edit_tests {
    use super::*;
    #[test]
    fn native_scalar_increment_reset_and_macro_ownership_are_transactional() {
        let mut e = Editor::default();
        let id = e.portable.ids[&1];
        e.selected = Some(id);
        assert!(e.adjust_control(1, false));
        assert_eq!(e.selected_control().unwrap().2, 221.);
        assert!(e.adjust_control(-10000, false));
        assert_eq!(e.selected_control().unwrap().2, 40.);
        assert!(!e.adjust_control(-1, false));
        assert!(e.adjust_control(0, true));
        assert_eq!(e.selected_control().unwrap().2, 220.);
        e.portable.timeline.macros[0]
            .mappings
            .push(signalweft_patch_format::Mapping {
                id: 1,
                parameter: 0,
                from: 220.,
                to: 440.,
                curve: None,
                invert: None,
            });
        let before = e.portable.scalars.clone();
        assert!(!e.adjust_control(1, false));
        assert_eq!(e.portable.scalars, before);
        assert!(e.status.contains("OWNED BY MACRO"));
    }
}

#[cfg(test)]
mod native_history_tests {
    use super::*;
    #[test]
    fn native_undo_restores_exact_authored_control_coordinates_and_identity() {
        let mut e = Editor::default();
        let baseline = e.portable.coordinates.clone();
        let ids = e.portable.ids.clone();
        let id = e.portable.ids[&1];
        e.selected = Some(id);
        assert!(e.adjust_control(1, false));
        assert_eq!(e.selected_control().unwrap().2, 221.);
        e.move_selected(10., 20.);
        assert_ne!(e.portable.coordinates, baseline);
        assert!(e.undo());
        assert_eq!(e.portable.coordinates, baseline);
        assert!(e.undo());
        assert_eq!(e.selected_control().unwrap().2, 220.);
        assert!(e.add());
        assert_ne!(e.portable.ids, ids);
        assert!(e.undo());
        assert_eq!(e.portable.ids, ids);
        assert_eq!(e.portable.next, 3);
        assert!(!e.undo());
        e.selected = Some(id);
        for _ in 0..40 {
            e.adjust_control(1, false);
        }
        assert_eq!(e.history.len(), MAX_EDITOR_HISTORY);
    }
}

#[cfg(test)]
mod native_redo_tests {
    use super::*;
    #[test]
    fn native_drag_records_one_position_edit_and_noop_is_not_history() {
        let mut e = Editor::default();
        let id = e.portable.ids[&1];
        let start = e.positions[&id];
        let original = e.portable.coordinates.clone();
        e.press(Point::new(start.x + 40., start.y + 12.));
        e.cancel_pointer();
        assert!(e.history.is_empty());
        e.press(Point::new(start.x + 40., start.y + 12.));
        assert!(e.drag(Point::new(start.x + 65., start.y + 22.)));
        assert!(e.drag(Point::new(start.x + 85., start.y + 32.)));
        assert!(e.history.is_empty());
        e.cancel_pointer();
        assert_eq!(e.history.len(), 1);
        let moved = e.portable.coordinates.clone();
        assert_ne!(moved, original);
        assert!(e.undo());
        assert_eq!(e.portable.coordinates, original);
        assert_eq!(e.positions[&id], start);
        assert!(!e.undo());
        assert!(e.redo());
        assert_eq!(e.portable.coordinates, moved);
        assert!(!e.redo());
    }
    #[test]
    fn redo_restores_snapshot_and_new_edits_invalidate_stale_future_and_gestures() {
        let mut e = Editor::default();
        let original = e.portable.ids.clone();
        assert!(e.add());
        let added = e.selected.unwrap();
        let added_ids = e.portable.ids.clone();
        assert!(e.undo());
        assert_eq!(e.portable.ids, original);
        assert!(e.redo());
        assert_eq!(e.portable.ids, added_ids);
        assert_eq!(e.selected, Some(added));
        e.pending = Some(Port {
            node: added,
            index: 0,
        });
        assert!(e.undo());
        assert!(e.pending.is_none());
        assert!(e.redo());
        assert!(e.pending.is_none());
        assert!(e.undo());
        let id = e.portable.ids[&1];
        e.selected = Some(id);
        assert!(e.adjust_control(1, false));
        assert!(!e.redo());
        assert_eq!(e.selected_control().unwrap().2, 221.);
        assert!(e.history.len() + e.future.len() <= MAX_EDITOR_HISTORY);
    }
}

#[cfg(test)]
mod catalog_viewport_tests {
    use super::*;
    #[test]
    fn filtered_catalog_and_large_rack_are_bounded_and_keyboard_reachable() {
        let mut e = Editor::default();
        e.edit_catalog_query("stereo spectral", false, false);
        assert!(!e.catalog_window().is_empty());
        assert!(e.catalog_window().iter().all(|&i| {
            ModuleKind::ALL[i]
                .descriptor()
                .name
                .to_ascii_lowercase()
                .contains("spectral")
        }));
        e.edit_catalog_query("no matching string", false, true);
        e.edit_catalog_query("zzzzzzzzz", false, false);
        assert!(e.catalog_window().is_empty());
        assert!(!e.add());
        e.edit_catalog_query("", false, true);
        e.catalog = ModuleKind::ALL
            .iter()
            .position(|k| *k == ModuleKind::Constant)
            .unwrap();
        for _ in 2..MAX_NATIVE_NODES {
            assert!(e.add());
        }
        assert!(!e.add());
        assert_eq!(e.positions.len(), MAX_NATIVE_NODES);
        let mut mesh = Mesh::new();
        mesh.build(&e, false, None);
        assert!(mesh.bytes.len() as u64 <= MESH_CAPACITY);
        e.select_edge(true);
        assert!(e.visible_point(e.selected.unwrap()).is_some());
        e.select_edge(false);
        assert!(e.visible_point(e.selected.unwrap()).is_some());
    }
}

#[cfg(test)]
mod native_layout_preview_tests {
    use super::*;
    #[test]
    fn native_topological_layout_is_explicit_deterministic_and_one_undo() {
        let mut e = Editor::default();
        let before = e.portable.coordinates.clone();
        let ids = e.portable.ids.clone();
        assert!(e.preview_layout());
        assert_eq!(e.portable.coordinates, before);
        let proposed = e.layout_preview.as_ref().unwrap().positions.clone();
        assert!(e.preview_layout());
        assert_eq!(e.layout_preview.as_ref().unwrap().positions, proposed);
        assert!(e.apply_layout());
        assert_ne!(e.portable.coordinates, before);
        assert_eq!(e.portable.ids, ids);
        assert!(e.undo());
        assert_eq!(e.portable.coordinates, before);
        assert!(e.preview_layout());
        e.selected = Some(e.portable.ids[&1]);
        e.move_selected(7., 0.);
        assert!(!e.apply_layout());
    }
}

#[cfg(test)]
mod native_timeline_inspector_tests {
    use super::*;
    #[test]
    fn native_timeline_inspector_uses_authored_ids_and_exact_reference_frames() {
        let mut e = Editor::default();
        e.portable.timeline.midi = Some(vec![
            signalweft_patch_format::MidiPoint {
                id: 1,
                ms: 1,
                status: 176,
                a: 7,
                b: 0,
                length: 3,
                time: Some(signalweft_patch_format::MidiTime {
                    numerator: 500000,
                    ppq: 480,
                }),
            },
            signalweft_patch_format::MidiPoint {
                id: 2,
                ms: 3,
                status: 176,
                a: 7,
                b: 0,
                length: 3,
                time: None,
            },
        ]);
        e.selected = Some(e.portable.ids[&1]);
        e.inspect_timeline();
        assert!(e.status.contains("#1 MIDI 1/2 F 50-50 AT 48000 HZ"));
        e.buffering_rate = 96000;
        e.inspect_timeline();
        assert!(e.status.contains("100-100 AT 96000 HZ"));
        e.selected = None;
        e.inspect_timeline();
        assert!(e.status.contains("ALL MIDI 2/2 F 100-288"));
    }
}
