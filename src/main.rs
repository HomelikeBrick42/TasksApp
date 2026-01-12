use eframe::egui;
use egui_file_dialog::FileDialog;
use serde::{Deserialize, Serialize};
use slotmap::{SlotMap, new_key_type};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Camera {
    position: egui::Pos2,
    view_height: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: egui::pos2(0.0, 0.0),
            view_height: 20.0,
        }
    }
}

new_key_type! {
    struct NodeId;
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Node {
    name: String,
    position: egui::Pos2,
    radius: f32,
    color: egui::Color32,
    description: String,
    connections: HashSet<NodeId>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Scene {
    camera: Camera,
    nodes: SlotMap<NodeId, Node>,

    #[serde(skip, default)]
    interaction_state: SceneInteractionState,
}

#[derive(Debug, Clone)]
struct Dragging {
    node_id: NodeId,
    drag_offset: egui::Vec2,
}

#[derive(Debug, Clone, Default)]
struct SceneInteractionState {
    selected_node: Option<NodeId>,
    node_dragging: Option<Dragging>,
    context_menu_node: Option<Option<NodeId>>,

    mouse_panning: Option<egui::Vec2>,
}

struct App {
    scene: Scene,

    file_dialog: FileDialog,
    file_interaction: FileInteraction,

    camera_window_open: bool,
}

enum FileInteraction {
    None,
    Save,
    Load,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let scene = cc
            .storage
            .and_then(|storage| storage.get_string("Scene"))
            .and_then(|string| serde_json::from_str(&string).ok())
            .unwrap_or_else(|| {
                let mut nodes = SlotMap::with_key();

                let second = nodes.insert(Node {
                    name: "Second".into(),
                    position: egui::pos2(5.0, -5.0),
                    radius: 1.0,
                    color: egui::Color32::BLUE,
                    description: "The second node".into(),
                    connections: HashSet::from([]),
                });
                nodes.insert(Node {
                    name: "First".into(),
                    position: egui::pos2(0.0, 0.0),
                    radius: 1.0,
                    color: egui::Color32::RED,
                    description: "The first node".into(),
                    connections: HashSet::from([second]),
                });

                Scene {
                    camera: Camera::default(),
                    nodes,

                    interaction_state: SceneInteractionState::default(),
                }
            });

        Self {
            scene,

            file_dialog: FileDialog::new()
                .add_file_filter_extensions("Tasks", vec!["tasks"])
                .default_file_filter("Tasks")
                .add_save_extension("Tasks", "tasks")
                .default_save_extension("Tasks"),
            file_interaction: FileInteraction::None,

            camera_window_open: false,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &eframe::egui::Context, #[expect(unused)] frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("Top Menu").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Reset Scene").clicked() {
                    self.scene = Scene::default();
                }
                if ui.button("Reset Camera").clicked() {
                    self.scene.camera = Camera::default();
                }
                if ui.button("Load").clicked() {
                    self.file_interaction = FileInteraction::Load;
                    self.file_dialog.pick_file();
                }
                if ui.button("Save").clicked() {
                    self.file_interaction = FileInteraction::Save;
                    self.file_dialog.save_file();
                }
                self.camera_window_open |= ui.button("Camera").clicked();
            });
        });

        self.file_dialog.update(ctx);
        if let Some(mut path) = self.file_dialog.take_picked() {
            match std::mem::replace(&mut self.file_interaction, FileInteraction::None) {
                FileInteraction::None => {}
                FileInteraction::Save => {
                    if path.extension().is_none() {
                        path.set_extension("tasks");
                    }
                    let state = serde_json::to_string(&self.scene).unwrap();
                    if let Err(e) = std::fs::write(&path, state) {
                        eprintln!("Error when writing scene '{}': {e}", path.to_string_lossy());
                    }
                }
                FileInteraction::Load => {
                    if let Ok(s) = std::fs::read_to_string(&path).inspect_err(|e| {
                        eprintln!("Error when loading scene '{}': {e}", path.to_string_lossy());
                    }) && let Ok(state) = serde_json::from_str(&s).inspect_err(|e| {
                        eprintln!(
                            "Error when deserialising scene '{}': {e}",
                            path.to_string_lossy(),
                        );
                    }) {
                        self.scene = state;
                    }
                }
            }
        }

        egui::Window::new("Camera")
            .resizable(false)
            .open(&mut self.camera_window_open)
            .show(ctx, |ui| {
                egui::Grid::new("Node").num_columns(2).show(ui, |ui| {
                    ui.label("Position:");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut self.scene.camera.position.x).prefix("x:"),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.scene.camera.position.y).prefix("y:"),
                        );
                    });
                    ui.end_row();

                    ui.label("View Height:");
                    ui.add(egui::DragValue::new(&mut self.scene.camera.view_height));
                    self.scene.camera.view_height = self.scene.camera.view_height.max(1.0);
                    ui.end_row();
                });
            });

        if let Some(node_id) = self.scene.interaction_state.selected_node
            && let Some(node) = self.scene.nodes.get_mut(node_id)
        {
            egui::Window::new("Selected Node").show(ctx, |ui| {
                egui::Grid::new("Node").num_columns(2).show(ui, |ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut node.name);
                    ui.end_row();

                    ui.label("Position:");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut node.position.x).prefix("x:"));
                        ui.add(egui::DragValue::new(&mut node.position.y).prefix("y:"));
                    });
                    ui.end_row();

                    ui.label("Radius:");
                    ui.add(egui::DragValue::new(&mut node.radius));
                    ui.end_row();

                    ui.label("Color:");
                    ui.color_edit_button_srgba(&mut node.color);
                    ui.end_row();
                });

                ui.text_edit_multiline(&mut node.description);
            });
        } else {
            self.scene.interaction_state.selected_node = None;
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let (response, painter) =
                    ui.allocate_painter(ui.available_size(), egui::Sense::all());
                let screen = response.rect;

                let to_world = |pos: egui::Pos2| {
                    ((pos.to_vec2() - screen.center().to_vec2()) / screen.height()
                        * self.scene.camera.view_height)
                        .to_pos2()
                        + self.scene.camera.position.to_vec2()
                };

                let to_screen = |pos: egui::Pos2| {
                    screen.center()
                        + (pos.to_vec2() - self.scene.camera.position.to_vec2()) * screen.height()
                            / self.scene.camera.view_height
                };
                let circle = |pos: egui::Pos2,
                              radius: f32,
                              color: egui::Color32,
                              egui::Stroke {
                                  width: stroke_width,
                                  color: stroke_color,
                              }| {
                    painter.add(egui::epaint::CircleShape {
                        center: to_screen(pos),
                        radius: radius * screen.height() / self.scene.camera.view_height,
                        fill: color,
                        stroke: egui::Stroke {
                            width: stroke_width * screen.height() / self.scene.camera.view_height,
                            color: stroke_color,
                        },
                    })
                };
                let text = |pos: egui::Pos2,
                            align: egui::Align2,
                            text: &str,
                            size: f32,
                            color: egui::Color32| {
                    painter.text(
                        to_screen(pos),
                        align,
                        text,
                        egui::FontId::proportional(
                            size * screen.height() / self.scene.camera.view_height,
                        ),
                        color,
                    )
                };
                let arrow =
                    |start: egui::Pos2, end: egui::Pos2, width: f32, color: egui::Color32| {
                        painter.arrow(
                            to_screen(start),
                            to_screen(end) - to_screen(start),
                            egui::Stroke {
                                width: width * screen.height() / self.scene.camera.view_height,
                                color,
                            },
                        )
                    };

                for node_id in self.scene.nodes.keys().collect::<Vec<_>>() {
                    let mut connections =
                        std::mem::take(&mut self.scene.nodes[node_id].connections);
                    connections.retain(|&other_id| {
                        let node = &self.scene.nodes[node_id];
                        let Some(other) = self.scene.nodes.get(other_id) else {
                            return false;
                        };
                        let distance =
                            node.position.distance(other.position) - (node.radius + other.radius);
                        if distance > 0.0 {
                            let node_to_other = (other.position - node.position).normalized();
                            arrow(
                                node.position + node_to_other * node.radius,
                                other.position - node_to_other * other.radius,
                                0.2,
                                node.color.lerp_to_gamma(other.color, 0.5),
                            );
                        }
                        true
                    });
                    self.scene.nodes[node_id].connections = connections;
                }
                for (node_id, node) in &self.scene.nodes {
                    circle(
                        node.position,
                        node.radius,
                        node.color,
                        egui::Stroke {
                            width: if self.scene.interaction_state.selected_node == Some(node_id) {
                                node.radius * 0.1
                            } else {
                                0.0
                            },
                            color: node.color + egui::Color32::from_rgb(100, 100, 100),
                        },
                    );
                    text(
                        node.position + egui::vec2(0.0, node.radius),
                        egui::Align2::CENTER_TOP,
                        &node.name,
                        1.0,
                        node.color,
                    );
                }

                let mouse_position = ui.input(|i| i.pointer.latest_pos().map(to_world));
                let interacted_node = if let Some(mouse_position) = mouse_position {
                    let mut interacted_node = None;
                    for (node_id, node) in &self.scene.nodes {
                        if node.position.distance_sq(mouse_position) <= node.radius * node.radius {
                            interacted_node = Some(node_id);
                        }
                    }
                    interacted_node
                } else {
                    None
                };

                if let Some(mouse_position) = mouse_position {
                    response.context_menu(|ui| {
                        self.scene
                            .interaction_state
                            .context_menu_node
                            .get_or_insert(interacted_node);

                        if let Some(Some(interacted_node_id)) =
                            self.scene.interaction_state.context_menu_node
                        {
                            if ui.button("Edit Node").clicked() {
                                self.scene.interaction_state.selected_node =
                                    Some(interacted_node_id);
                            }
                            if ui.button("Duplicate Node").clicked() {
                                let node = self.scene.nodes.insert(Node {
                                    position: mouse_position,
                                    ..self.scene.nodes[interacted_node_id].clone()
                                });
                                self.scene.interaction_state.selected_node = Some(node);
                            }
                            if let Some(selected_node_id) =
                                self.scene.interaction_state.selected_node
                                && selected_node_id != interacted_node_id
                                && let Some(selected_node) =
                                    self.scene.nodes.get_mut(selected_node_id)
                            {
                                if selected_node.connections.contains(&interacted_node_id) {
                                    if ui.button("Remove Connection").clicked() {
                                        selected_node.connections.remove(&interacted_node_id);
                                    }
                                } else {
                                    #[allow(clippy::collapsible_else_if)]
                                    if ui.button("Add Connection").clicked() {
                                        selected_node.connections.insert(interacted_node_id);
                                    }
                                }
                            }
                            if ui.button("Delete Node").clicked() {
                                self.scene.nodes.remove(interacted_node_id);
                            }
                        } else {
                            #[expect(clippy::collapsible_else_if)]
                            if ui.button("New Node").clicked() {
                                let node = self.scene.nodes.insert(Node {
                                    name: "Node".into(),
                                    position: mouse_position,
                                    radius: 1.0,
                                    color: egui::Color32::WHITE,
                                    description: "".into(),
                                    connections: HashSet::new(),
                                });
                                self.scene.interaction_state.selected_node = Some(node);
                            }
                        }
                    });
                }

                if !response.context_menu_opened() {
                    self.scene.interaction_state.context_menu_node = None;

                    if response.clicked_by(egui::PointerButton::Primary) {
                        self.scene.interaction_state.selected_node = interacted_node;
                    }

                    if response.drag_started_by(egui::PointerButton::Primary)
                        && let Some(interacted_node) = interacted_node
                        && let Some(mouse_position) = mouse_position
                    {
                        self.scene.interaction_state.node_dragging = Some(Dragging {
                            node_id: interacted_node,
                            drag_offset: self.scene.nodes[interacted_node].position
                                - mouse_position,
                        });
                    } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                        self.scene.interaction_state.node_dragging = None;
                    } else if let Some(dragging) = &self.scene.interaction_state.node_dragging
                        && let Some(mouse_position) = mouse_position
                        && let Some(node) = self.scene.nodes.get_mut(dragging.node_id)
                    {
                        node.position = mouse_position + dragging.drag_offset;
                    } else {
                        self.scene.interaction_state.node_dragging = None;
                    }

                    if response.drag_started_by(egui::PointerButton::Secondary)
                        && let Some(mouse_position) = mouse_position
                    {
                        let relative_position = (self.scene.camera.position - mouse_position)
                            / self.scene.camera.view_height;
                        self.scene.interaction_state.mouse_panning = Some(relative_position);
                    } else if response.drag_stopped_by(egui::PointerButton::Secondary) {
                        self.scene.interaction_state.mouse_panning = None;
                    } else if let Some(previous_relative_position) =
                        &mut self.scene.interaction_state.mouse_panning
                        && let Some(mouse_position) = mouse_position
                    {
                        let relative_position = (self.scene.camera.position - mouse_position)
                            / self.scene.camera.view_height;
                        let delta = relative_position - *previous_relative_position;
                        self.scene.camera.position += delta * self.scene.camera.view_height;
                        *previous_relative_position = relative_position;
                    } else {
                        self.scene.interaction_state.mouse_panning = None;
                    }

                    if response.hovered() {
                        ui.input(|i| {
                            if i.raw_scroll_delta.y != 0.0 {
                                let relative_position = mouse_position.map(|mouse_position| {
                                    (
                                        mouse_position,
                                        (self.scene.camera.position - mouse_position)
                                            / self.scene.camera.view_height,
                                    )
                                });
                                self.scene.camera.view_height *=
                                    (-i.raw_scroll_delta.y * 0.01).exp();
                                self.scene.camera.view_height =
                                    self.scene.camera.view_height.max(1.0);
                                if let Some((mouse_position, relative_position)) = relative_position
                                {
                                    self.scene.camera.position = mouse_position
                                        + relative_position * self.scene.camera.view_height;
                                }
                            }
                        });
                    }
                }
            });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("Scene", serde_json::to_string(&self.scene).unwrap());
    }
}

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "Tasks App",
        eframe::NativeOptions {
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
