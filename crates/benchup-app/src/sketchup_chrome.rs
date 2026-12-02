//! SketchUp Pro classic desktop chrome: 8-menu bar, top toolbars, and Large Tool Set.
use super::*;
use benchup_core::{FaceStyle, Projection, StandardView};

impl BenchUpApp {
    pub(super) fn file_menu_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let colors = Palette::for_ui(ui);
        ui.visuals_mut().override_text_color = Some(colors.ink);
        for (label, icon, modifiers, key, action) in [
            (tr!("app.new_project"), "new", egui::Modifiers::COMMAND, Key::N, 0),
            (tr!("common.open"), "open", egui::Modifiers::COMMAND, Key::O, 1),
            (tr!("common.save"), "save", egui::Modifiers::COMMAND, Key::S, 2),
            (
                tr!("app.save_as"),
                "save",
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                Key::S,
                3,
            ),
        ] {
            let shortcut = ctx.format_shortcut(&egui::KeyboardShortcut::new(modifiers, key));
            if ui
                .add(Self::menu_item_button(ui, label, Some(icon)).shortcut_text(shortcut))
                .clicked()
            {
                match action {
                    0 => self.request_project(projects::Action::New, ctx),
                    1 => self.request_project(projects::Action::Open, ctx),
                    2 => self.save_project(ctx, false),
                    _ => self.save_project(ctx, true),
                }
                ui.close();
            }
            if action == 1 {
                self.recent_projects_menu(ui, ctx);
            }
        }
        if self.account.sharing_available()
            && ui
                .add(Self::menu_item_button(
                    ui,
                    self.share_menu_label(),
                    Some("share"),
                ))
                .clicked()
        {
            self.start_sharing(ctx);
            ui.close();
        }
        ui.separator();
        Self::menu_submenu(ui, tr!("app.import"), None, |ui| {
            for (extension, label, help) in [
                (
                    "skp",
                    tr!("app.sketchup_skp"),
                    tr!("app.editable_groups_holes_and_solid_colors_no_textures"),
                ),
                (
                    "stl",
                    tr!("app.stl_stl_millimetres"),
                    tr!("app.ascii_or_binary_geometry_only_coordinates_interpreted_as"),
                ),
                (
                    "obj",
                    tr!("app.wavefront_obj_obj_metres"),
                    tr!("app.faces_and_lines_including_negative_vertex_indices_metres"),
                ),
                (
                    "dxf",
                    tr!("app.dxf_2d_dxf"),
                    tr!("app.text_dxf_line_straight_lwpolyline_arc_and_circle"),
                ),
            ] {
                if ui
                    .add(Self::menu_item_button(ui, label, None))
                    .on_hover_text(help)
                    .clicked()
                    && !self.project.blocked()
                {
                    self.project.import_format = extension.into();
                    self.import_model(ctx);
                    ui.close();
                }
            }
        });
        Self::menu_submenu(ui, tr!("app.export"), None, |ui| {
            for (stl, label, help) in [
                (
                    false,
                    tr!("app.wavefront_obj_obj"),
                    tr!("app.visible_edges_and_triangulated_faces_in_metres_z"),
                ),
                (
                    true,
                    tr!("app.stl_stl_millimetres"),
                    tr!("app.binary_stl_of_visible_faces_in_millimetres_z"),
                ),
            ] {
                if ui
                    .add(Self::menu_item_button(ui, label, None))
                    .on_hover_text(help)
                    .clicked()
                    && !self.project.blocked()
                {
                    self.project.export_stl = stl;
                    self.export_model(ctx);
                    ui.close();
                }
            }
        });
        ui.separator();
        if ui
            .add(Self::menu_item_button(
                ui,
                tr!("app.settings"),
                Some("settings"),
            ))
            .clicked()
        {
            self.settings_open = true;
            ui.close();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.separator();
            if ui
                .add(Self::menu_item_button(ui, tr!("app.quit"), None))
                .clicked()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                ui.close();
            }
        }
    }

    pub(super) fn edit_menu_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let colors = Palette::for_ui(ui);
        ui.visuals_mut().override_text_color = Some(colors.ink);
        Self::configure_entity_menu(ui);
        for (redo, action, label, modifiers) in [
            (
                false,
                tr!("common.undo"),
                self.doc.history.undo_label().map(str::to_owned),
                egui::Modifiers::COMMAND,
            ),
            (
                true,
                tr!("common.redo"),
                self.doc.history.redo_label().map(str::to_owned),
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            ),
        ] {
            let enabled = label.is_some();
            let label = label
                .map(|label| tr!("app.history_menu_action", action = action, label = label))
                .unwrap_or_else(|| action.to_owned());
            let shortcut = ctx.format_shortcut(&egui::KeyboardShortcut::new(modifiers, Key::Z));
            if ui
                .add_enabled(
                    enabled,
                    Self::menu_item_button(ui, label, Some(if redo { "redo" } else { "undo" }))
                        .shortcut_text(shortcut),
                )
                .clicked()
            {
                self.undo(ctx, redo);
                ui.close();
            }
        }
        ui.separator();
        if ui.add(Self::menu_item_button(ui,tr!("shortcuts.select_all"),None)
            .shortcut_text(ctx.format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND,Key::A)))).clicked() {
            self.select_all_visible(); ui.close();
        }
        let deselect = if ctx.os()==egui::os::OperatingSystem::Mac {
            egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::A)
        } else {egui::KeyboardShortcut::new(egui::Modifiers::CTRL,Key::T)};
        if ui.add_enabled(!self.selected.is_empty(),Self::menu_item_button(ui,tr!("app.deselect_all"),None)
            .shortcut_text(ctx.format_shortcut(&deselect))).clicked() { self.selected.clear();ui.close(); }
        if ui.add(Self::menu_item_button(ui,tr!("app.invert_selection"),None)).clicked() {
            let previous=std::mem::take(&mut self.selected);
            self.select_all_visible();
            self.selected.retain(|id|!previous.contains(id));
            ui.close();
        }
        ui.separator();
        self.context_position = None;
        self.entity_menu(ui, |_, _| {});
        ui.separator();
        if ui
            .add_enabled(
                !self.doc.model.guides.is_empty() && !self.project.blocked(),
                Self::menu_item_button(ui, tr!("app.delete_guides"), None),
            )
            .clicked()
        {
            self.delete_construction_guides(ctx);
            ui.close();
        }
    }

    pub(super) fn woodworking_menu_items(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui
            .add_enabled(
                self.selected_fastener_pair(ctx).is_some(),
                Self::menu_item_button(
                    ui,
                    tr!("app.wood_joinery"),
                    Some("connections/wood_joinery"),
                ),
            )
            .clicked()
        {
            self.context_action(ctx, context_menu::ContextAction::WoodJoinery);
            ui.close();
        }
        ui.separator();
        let editable = !self.selected.is_empty() && !self.doc.model.selection_protected(&self.selected);
        if ui
            .add_enabled(
                editable,
                Self::menu_item_button(ui, tr!("app.clean_aligned_vertices"), Some("clean_aligned")),
            )
            .clicked()
        {
            self.context_action(ctx, ContextAction::CleanAligned);
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(
                !self.project.blocked(),
                Self::menu_item_button(
                    ui,
                    tr!("app.generate_time_cost_estimates"),
                    Some("export_pdf"),
                ),
            )
            .on_hover_text(tr!("app.export_time_and_cost_estimates_as_pdf"))
            .clicked()
        {
            self.export_time_estimates(ctx);
            ui.close();
        }
        if ui
            .add_enabled(
                !self.project.blocked(),
                Self::menu_item_button(ui, tr!("app.print_workshop_labels"), Some("export_pdf")),
            )
            .on_hover_text(tr!("app.create_a_printable_label_for_each_piece_in"))
            .clicked()
        {
            self.prepare_cut_report(CutReport::WorkshopLabels);
            ui.close();
        }
        if ui
            .add_enabled(
                !self.project.blocked(),
                Self::menu_item_button(
                    ui,
                    tr!("app.prepare_cutting_plan"),
                    Some("dimension"),
                ),
            )
            .on_hover_text(tr!("app.summarize_matching_parts_and_export_finished_cutting_dimensions"))
            .clicked()
        {
            self.prepare_cut_report(CutReport::CuttingPlan);
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(
                !self.project.blocked(),
                Self::menu_item_button(ui, tr!("app.screenshot"), Some("screenshot")),
            )
            .clicked()
        {
            self.screenshot.open = true;
            ui.close();
        }
    }

    pub(super) fn help_menu_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let colors = Palette::for_ui(ui);
        ui.visuals_mut().override_text_color = Some(colors.ink);
        if self.general_settings.workspace_style == settings::WorkspaceStyle::SketchUpPro {
            if ui
                .add(Self::menu_item_button(
                    ui,
                    tr!("sidebar.instructor"),
                    Some("instructor"),
                ))
                .clicked()
            {
                self.open_tray_section(ctx, sidebar::InspectorSection::Instructor);
                ui.close();
            }
            ui.separator();
        }
        if ui
            .add(Self::menu_item_button(ui, tr!("app.keyboard_shortcuts"), None))
            .clicked()
        {
            self.help = true;
            ui.close();
        }
        ui.separator();
        if ui
            .add(Self::menu_item_button(ui, tr!("app.suggest_a_feature"), Some("suggest_feature")))
            .clicked()
        {
            crate::system_info::request_issue(ctx);
            ui.close();
        }
        if ui
            .add(Self::menu_item_button(ui, tr!("app.report_a_bug"), None))
            .clicked()
        {
            crate::system_info::request_issue(ctx);
            ui.close();
        }
        if ui
            .add(Self::menu_item_button(ui, tr!("app.github"), None))
            .clicked()
        {
            ctx.open_url(egui::OpenUrl::new_tab(
                "https://github.com/BenchUp3D/editor",
            ));
            ui.close();
        }
        ui.separator();
        if ui
            .add(Self::menu_item_button(
                ui,
                tr!("app.download_desktop_app"),
                Some("import"),
            ))
            .clicked()
        {
            ctx.open_url(egui::OpenUrl::new_tab(
                "https://benchup3d.github.io/editor/",
            ));
            ui.close();
        }
        if ui
            .add(Self::menu_item_button(ui, tr!("app.release_notes"), None))
            .clicked()
        {
            self.release_notes.open();
            ui.close();
        }
        #[cfg(not(target_arch = "wasm32"))]
        if ui
            .add(Self::menu_item_button(
                ui,
                tr!("app.check_for_updates"),
                Some("import"),
            ))
            .clicked()
        {
            self.updates.open = true;
            self.updates.check(ctx, false);
            ui.close();
        }
        ui.separator();
        if ui
            .add(Self::menu_item_button(
                ui,
                tr!("app.system_information"),
                None,
            ))
            .clicked()
        {
            crate::system_info::open(ctx);
            ui.close();
        }
        if ui
            .add(Self::menu_item_button(
                ui,
                tr!("app.about_benchup"),
                Some("info"),
            ))
            .clicked()
        {
            self.about = true;
            ui.close();
        }
    }

    pub(super) fn sketchup_menu_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let colors = Palette::for_ui(ui);
        Self::app_bar_menu(ui, tr!("app.file"), |ui| self.file_menu_contents(ui, ctx));
        Self::app_bar_menu(ui, tr!("app.edit"), |ui| self.edit_menu_contents(ui, ctx));
        Self::app_bar_menu(ui, tr!("app.view"), |ui| {
            ui.visuals_mut().override_text_color = Some(colors.ink);
            Self::configure_entity_menu(ui);
            Self::menu_submenu(ui, tr!("app.toolbars"), Some("large_tool_set"), |ui| {
                Self::configure_entity_menu(ui);
                let mut large =
                    self.general_settings.left_toolbar == settings::LeftToolbarStyle::LargeToolSet;
                if Self::menu_checkbox(ui, &mut large, tr!("app.large_tool_set")).changed() {
                    self.general_settings.left_toolbar = if large {
                        settings::LeftToolbarStyle::LargeToolSet
                    } else {
                        settings::LeftToolbarStyle::CompactRail
                    };
                }
                ui.separator();
                Self::menu_checkbox(
                    ui,
                    &mut self.general_settings.toolbars.principal,
                    tr!("app.principal_toolbar"),
                );
                Self::menu_checkbox(
                    ui,
                    &mut self.general_settings.toolbars.views,
                    tr!("app.views_toolbar"),
                );
                Self::menu_checkbox(
                    ui,
                    &mut self.general_settings.toolbars.styles,
                    tr!("app.styles_toolbar"),
                );
                Self::menu_checkbox(
                    ui,
                    &mut self.general_settings.toolbars.shadows,
                    tr!("app.shadows_toolbar"),
                );
                ui.separator();
                Self::menu_submenu(ui, tr!("app.workspace_style"), None, |ui| {
                    for (style, label) in [
                        (
                            settings::WorkspaceStyle::SketchUpPro,
                            tr!("app.sketchup_pro_layout"),
                        ),
                        (
                            settings::WorkspaceStyle::BenchUpClassic,
                            tr!("app.benchup_classic_layout"),
                        ),
                    ] {
                        let mut active = self.general_settings.workspace_style == style;
                        if Self::menu_checkbox(ui, &mut active, label).changed() {
                            self.general_settings.workspace_style = style;
                            ui.close();
                        }
                    }
                });
            });
            Self::menu_submenu(ui, tr!("app.face_style"), Some("display"), |ui| {
                Self::configure_entity_menu(ui);
                let before = self.doc.display.face_style;
                for style in FaceStyle::ALL {
                    let mut active = self.doc.display.face_style == style;
                    if Self::menu_checkbox(ui, &mut active, style.label()).changed() {
                        self.doc.display.face_style = style;
                        if before != self.doc.display.face_style {
                            self.changed(ctx);
                        }
                        ui.close();
                    }
                }
            });
            Self::menu_submenu(ui, tr!("app.edge_style"), Some("edge_style"), |ui| {
                Self::configure_entity_menu(ui);
                let before = self.doc.display.clone();
                let d = &mut self.doc.display;
                for (value, label) in [
                    (&mut d.edges, tr!("sidebar.edges")),
                    (&mut d.back_edges, tr!("sidebar.back_edges")),
                    (&mut d.profiles, tr!("sidebar.profiles")),
                    (&mut d.depth_cue, tr!("sidebar.depth_cue")),
                    (&mut d.endpoints, tr!("sidebar.endpoints")),
                    (&mut d.extensions, tr!("sidebar.extensions")),
                ] {
                    Self::menu_checkbox(ui, value, label);
                }
                if before != self.doc.display {
                    self.changed(ctx);
                }
            });
            let before = self.doc.display.clone();
            Self::menu_checkbox(ui, &mut self.doc.display.shadows, tr!("sidebar.shadows"));
            Self::menu_checkbox(ui, &mut self.doc.display.fog, tr!("sidebar.fog"));
            if before != self.doc.display {
                self.changed(ctx);
            }
            ui.separator();
            self.view_menu(ui);
        });
        Self::app_bar_menu(ui, tr!("app.camera"), |ui| {
            ui.visuals_mut().override_text_color = Some(colors.ink);
            Self::configure_entity_menu(ui);
            if ui
                .add_enabled(
                    !self.camera_back.is_empty(),
                    Self::menu_item_button(ui, tr!("app.camera_previous"), Some("camera_previous"))
                        .shortcut_text("Alt+←"),
                )
                .clicked()
            {
                self.camera_previous(ctx);
                ui.close();
            }
            if ui
                .add_enabled(
                    !self.camera_forward.is_empty(),
                    Self::menu_item_button(ui, tr!("app.camera_next"), Some("camera_next"))
                        .shortcut_text("Alt+→"),
                )
                .clicked()
            {
                self.camera_next(ctx);
                ui.close();
            }
            ui.separator();
            Self::menu_submenu(ui, tr!("app.standard_views"), Some("view"), |ui| {
                Self::configure_entity_menu(ui);
                for (index, view) in StandardView::ALL.iter().enumerate() {
                    let mut selected = self.doc.camera.standard_view() == Some(*view);
                    if Self::menu_checkbox(ui, &mut selected, view.label())
                        .on_hover_text(format!("Alt+{}", index + 1))
                        .changed()
                    {
                        self.set_standard_view(*view, ctx);
                        ui.close();
                    }
                }
            });
            let mut perspective = self.doc.camera.projection == Projection::Perspective;
            if Self::menu_checkbox(ui, &mut perspective, tr!("view_controls.perspective")).changed() {
                self.set_projection(Projection::Perspective, ctx);
                ui.close();
            }
            let mut parallel = self.doc.camera.projection == Projection::Parallel;
            if Self::menu_checkbox(ui, &mut parallel, tr!("view_controls.parallel")).changed() {
                self.set_projection(Projection::Parallel, ctx);
                ui.close();
            }
            ui.separator();
            for tool in [Tool::Orbit, Tool::Pan, Tool::Zoom, Tool::Walk] {
                if self.tool_menu_item(ui, tool, self.tool == tool).clicked() {
                    self.set_tool(tool);
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .add(
                    Self::menu_item_button(ui, tr!("app.zoom_extents"), Some("fit"))
                        .shortcut_text("Shift+Z"),
                )
                .clicked()
            {
                self.fit(ctx);
                ui.close();
            }
            if ui
                .add_enabled(
                    !self.selected.is_empty(),
                    Self::menu_item_button(ui, tr!("app.zoom_selection"), Some("fit_selection")),
                )
                .clicked()
            {
                self.fit_selection(ctx);
                ui.close();
            }
            if ui
                .add(Self::menu_item_button(
                    ui,
                    tr!("app.center_view_on_axis_origin_0_0_0"),
                    Some("origin"),
                ))
                .clicked()
            {
                self.fit_origin(ctx);
                ui.close();
            }
            if ui
                .add(Self::menu_item_button(
                    ui,
                    tr!("view_controls.reset_camera"),
                    None,
                ))
                .clicked()
            {
                let before = self.doc.camera.clone();
                self.doc.camera = Camera::default();
                self.doc.camera.fit(
                    self.doc.model.bounds(),
                    dv(self.viewport.size().max(Vec2::splat(1.))),
                );
                self.record_camera_history(before);
                self.changed(ctx);
                ui.close();
            }
        });
        Self::app_bar_menu(ui, tr!("app.draw"), |ui| {
            ui.visuals_mut().override_text_color = Some(colors.ink);
            Self::configure_entity_menu(ui);
            Self::menu_submenu(ui, tr!("app.lines"), None, |ui| {
                for tool in [Tool::Line, Tool::Freehand] {
                    if self.tool_menu_item(ui, tool, self.tool == tool).clicked() {
                        self.set_tool(tool);
                        ui.close();
                    }
                }
            });
            Self::menu_submenu(ui, tr!("app.shapes"), None, |ui| {
                for tool in [Tool::Rectangle, Tool::Circle, Tool::Polygon, Tool::Sphere, Tool::Cylinder, Tool::Prism, Tool::Frustum, Tool::NurbsSurface] {
                    if self.tool_menu_item(ui, tool, self.tool == tool).clicked() {
                        self.set_tool(tool);
                        ui.close();
                    }
                }
            });
        });
        Self::app_bar_menu(ui, tr!("app.tools"), |ui| {
            ui.visuals_mut().override_text_color = Some(colors.ink);
            Self::configure_entity_menu(ui);
            for tool in [
                Tool::Select,
                Tool::Erase,
                Tool::Paint,
                Tool::Move,
                Tool::Rotate,
                Tool::Scale,
                Tool::PushPull,
                Tool::Offset,
            ] {
                if self.tool_menu_item(ui, tool, self.tool == tool).clicked() {
                    self.set_tool(tool);
                    ui.close();
                }
            }
            ui.separator();
            for tool in Tool::MEASUREMENT_MENU {
                if self.tool_menu_item(ui, tool, self.tool == tool).clicked() {
                    self.set_tool(tool);
                    ui.close();
                }
            }
            ui.separator();
            Self::menu_submenu(ui, tr!("app.solid_tools"), None, |ui| {
                for tool in Tool::SOLID {
                    if self.tool_menu_item(ui, tool, self.tool == tool).clicked() {
                        self.start_solid_tool(tool, ctx);
                        ui.close();
                    }
                }
            });
            Self::menu_submenu(ui, tr!("app.woodworking"), None, |ui| {
                Self::configure_entity_menu(ui);
                if self
                    .tool_menu_item(
                        ui,
                        Tool::GrainDirection,
                        self.tool == Tool::GrainDirection,
                    )
                    .clicked()
                {
                    self.set_tool(Tool::GrainDirection);
                    ui.close();
                }
                ui.separator();
                self.woodworking_menu_items(ui, ctx);
            });
        });
        Self::app_bar_menu(ui, tr!("app.window"), |ui| {
            if ui.checkbox(&mut self.general_settings.zenmux.open, tr!("ai.modeling")).changed() {ui.close();}

            ui.visuals_mut().override_text_color = Some(colors.ink);
            Self::configure_entity_menu(ui);
            Self::menu_submenu(ui, tr!("app.default_tray"), Some("panel"), |ui| {
                Self::configure_entity_menu(ui);
                let toggle_label = if self.inspector {
                    tr!("app.hide_default_tray")
                } else {
                    tr!("app.show_default_tray")
                };
                if ui
                    .add(Self::menu_item_button(ui, toggle_label, Some("panel")))
                    .clicked()
                {
                    self.inspector = !self.inspector;
                    ui.close();
                }
                ui.separator();
                for section in self.inspector_order {
                    if ui
                        .add(Self::menu_item_button(
                            ui,
                            section.title_for(true),
                            Some(section.id()),
                        ))
                        .clicked()
                    {
                        self.open_tray_section(ctx, section);
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui
                .add(Self::menu_item_button(ui, tr!("app.model_info"), Some("units")))
                .clicked()
            {
                self.open_tray_section(ctx, sidebar::InspectorSection::Units);
                ui.close();
            }
            if ui
                .add(Self::menu_item_button(
                    ui,
                    tr!("app.preferences"),
                    Some("settings"),
                ))
                .clicked()
            {
                self.settings_open = true;
                ui.close();
            }
            if ui
                .add(
                    Self::menu_item_button(ui, tr!("app.keyboard_shortcuts"), Some("settings_shortcuts"))
                        .shortcut_text("F1"),
                )
                .clicked()
            {
                self.help = true;
                ui.close();
            }
        });
        Self::app_bar_menu(ui, tr!("app.help"), |ui| self.help_menu_contents(ui, ctx));
    }

    pub(super) fn sketchup_top_toolbar(&mut self, ui: &mut egui::Ui) {
        if self.general_settings.workspace_style != settings::WorkspaceStyle::SketchUpPro {
            return;
        }
        let tb = self.general_settings.toolbars;
        if !tb.principal && !tb.views && !tb.styles && !tb.shadows {
            return;
        }
        let colors = Palette::for_ui(ui);
        let faces = FacePalette::for_ui(ui);
        let ctx = ui.ctx().clone();
        egui::Panel::top("sketchup_toolbar")
            .exact_size(38.)
            .frame(
                egui::Frame::new()
                    .fill(colors.canvas)
                    .stroke(Stroke::new(1., colors.border))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| {
                let scroll = egui::ScrollArea::horizontal()
                    .id_salt("sketchup_top_toolbar_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.;
                            let mut any_group = false;

                            if tb.principal {
                                any_group = true;
                                for (redo, kind, action, label) in [
                                    (
                                        false,
                                        "undo",
                                        tr!("common.undo"),
                                        self.doc.history.undo_label().map(str::to_owned),
                                    ),
                                    (
                                        true,
                                        "redo",
                                        tr!("common.redo"),
                                        self.doc.history.redo_label().map(str::to_owned),
                                    ),
                                ] {
                                    let enabled = label.is_some();
                                    let tip = label
                                        .map(|l| tr!("app.history_menu_action", action = action, label = l))
                                        .unwrap_or_else(|| action.to_owned());
                                    if Self::icon_button(ui, kind, &tip, enabled, colors.ink) {
                                        self.undo(&ctx, redo);
                                    }
                                }
                                self.toolbar_tool_button(ui, Tool::Select);
                                let can_component = !self.selected.is_empty()
                                    && !self.doc.model.selection_protected(&self.selected);
                                if Self::icon_button(
                                    ui,
                                    "component",
                                    tr!("context_menu.create_component"),
                                    can_component,
                                    colors.ink,
                                ) {
                                    self.context_action(&ctx, ContextAction::Component);
                                }
                                self.toolbar_tool_button(ui, Tool::Paint);
                                self.toolbar_tool_button(ui, Tool::Erase);
                                if Self::icon_button(
                                    ui,
                                    "save",
                                    tr!("common.save"),
                                    !self.project.blocked(),
                                    colors.ink,
                                ) {
                                    self.save_project(&ctx, false);
                                }
                            }

                            if tb.views {
                                if any_group {
                                    ui.separator();
                                }
                                any_group = true;
                                for view in [
                                    StandardView::Iso,
                                    StandardView::Top,
                                    StandardView::Front,
                                    StandardView::Right,
                                    StandardView::Back,
                                    StandardView::Left,
                                ] {
                                    let selected = self.doc.camera.standard_view() == Some(view);
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(28., 28.),
                                        Sense::click(),
                                    );
                                    response.widget_info(|| {
                                        egui::WidgetInfo::selected(
                                            egui::Role::RadioButton,
                                            true,
                                            selected,
                                            view.label(),
                                        )
                                    });
                                    if selected {
                                        ui.painter().rect(
                                            rect,
                                            4,
                                            colors.selected,
                                            Stroke::new(1.2, colors.accent),
                                            egui::StrokeKind::Inside,
                                        );
                                    } else if response.hovered() {
                                        ui.painter().rect_filled(rect, 4, colors.hovered);
                                    }
                                    sidebar::standard_view_preview(
                                        ui.painter(),
                                        rect.shrink(4.),
                                        view,
                                        colors,
                                        faces,
                                    );
                                    if response
                                        .on_hover_text(tr!("view_controls.view", view.label()))
                                        .clicked()
                                    {
                                        self.set_standard_view(view, &ctx);
                                    }
                                }
                                let parallel = self.doc.camera.projection == Projection::Parallel;
                                if Self::toolbar_toggle_button(
                                    ui,
                                    if parallel {
                                        "camera_parallel"
                                    } else {
                                        "camera_perspective"
                                    },
                                    if parallel {
                                        tr!("view_controls.parallel")
                                    } else {
                                        tr!("view_controls.perspective")
                                    },
                                    parallel,
                                    colors,
                                ) {
                                    let next = if parallel {
                                        Projection::Perspective
                                    } else {
                                        Projection::Parallel
                                    };
                                    self.set_projection(next, &ctx);
                                }
                                if Self::icon_button(
                                    ui,
                                    "zoom_extents",
                                    &format!("{} (Shift+Z)", tr!("app.zoom_extents")),
                                    true,
                                    colors.ink,
                                ) {
                                    self.fit(&ctx);
                                }
                                if Self::icon_button(
                                    ui,
                                    "camera_previous",
                                    &format!("{} (Alt+←)", tr!("app.camera_previous")),
                                    !self.camera_back.is_empty(),
                                    colors.ink,
                                ) {
                                    self.camera_previous(&ctx);
                                }
                                if Self::icon_button(
                                    ui,
                                    "camera_next",
                                    &format!("{} (Alt+→)", tr!("app.camera_next")),
                                    !self.camera_forward.is_empty(),
                                    colors.ink,
                                ) {
                                    self.camera_next(&ctx);
                                }
                            }

                            if tb.styles {
                                if any_group {
                                    ui.separator();
                                }
                                any_group = true;
                                if Self::toolbar_toggle_button(
                                    ui,
                                    "x_ray",
                                    tr!("sidebar.x_ray"),
                                    self.doc.display.x_ray,
                                    colors,
                                ) {
                                    self.doc.display.x_ray = !self.doc.display.x_ray;
                                    self.changed(&ctx);
                                }
                                if Self::toolbar_toggle_button(
                                    ui,
                                    "back_edges",
                                    &format!("{} (K)", tr!("sidebar.back_edges")),
                                    self.doc.display.back_edges,
                                    colors,
                                ) {
                                    self.doc.display.back_edges = !self.doc.display.back_edges;
                                    self.changed(&ctx);
                                }
                                for style in FaceStyle::ALL {
                                    let selected = self.doc.display.face_style == style;
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(28., 28.),
                                        Sense::click(),
                                    );
                                    response.widget_info(|| {
                                        egui::WidgetInfo::selected(
                                            egui::Role::RadioButton,
                                            true,
                                            selected,
                                            style.label(),
                                        )
                                    });
                                    if selected {
                                        ui.painter().rect(
                                            rect,
                                            4,
                                            colors.selected,
                                            Stroke::new(1.2, colors.accent),
                                            egui::StrokeKind::Inside,
                                        );
                                    } else if response.hovered() {
                                        ui.painter().rect_filled(rect, 4, colors.hovered);
                                    }
                                    sidebar::face_style_preview(
                                        ui.painter(),
                                        rect.shrink(4.),
                                        style,
                                        colors,
                                        faces,
                                    );
                                    if response.on_hover_text(style.label()).clicked() {
                                        self.doc.display.face_style = style;
                                        self.changed(&ctx);
                                    }
                                }
                            }

                            if tb.shadows {
                                if any_group {
                                    ui.separator();
                                }
                                if Self::toolbar_toggle_button(
                                    ui,
                                    "shadows",
                                    tr!("sidebar.display_shadows"),
                                    self.doc.display.shadows,
                                    colors,
                                ) {
                                    self.doc.display.shadows = !self.doc.display.shadows;
                                    self.changed(&ctx);
                                }
                            }
                        });
                    });
                let _ = scroll;
            });
    }

    fn toolbar_toggle_button(
        ui: &mut egui::Ui,
        icon: &str,
        label: &str,
        active: bool,
        colors: Palette,
    ) -> bool {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(28., 28.), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
        if active {
            ui.painter().rect(
                rect,
                4,
                colors.selected,
                Stroke::new(1.2, colors.accent),
                egui::StrokeKind::Inside,
            );
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 4, colors.hovered);
        }
        icons::line_icon(
            ui.painter(),
            rect.center(),
            icon,
            if active { colors.accent } else { colors.ink },
        );
        response.on_hover_text(label).clicked()
    }

    fn toolbar_tool_button(&mut self, ui: &mut egui::Ui, tool: Tool) {
        let colors = Palette::for_ui(ui);
        let active = self.tool == tool;
        let (rect, response) = ui.allocate_exact_size(egui::vec2(28., 28.), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, active, tool.label())
        });
        if active {
            ui.painter().rect(
                rect,
                4,
                colors.selected,
                Stroke::new(1.2, colors.accent),
                egui::StrokeKind::Inside,
            );
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 4, colors.hovered);
        }
        icons::ui_tool(ui.painter(), rect.shrink(4.), tool);
        if self.tool_tooltip(response, tool).clicked() {
            self.set_tool(tool);
        }
    }

    pub(super) fn large_tool_set(&mut self, ui: &mut egui::Ui) {
        let colors = Palette::for_ui(ui);
        let ctx = ui.ctx().clone();
        egui::Panel::left("tools")
            .exact_size(94.)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(colors.paper)
                    .stroke(Stroke::new(1., colors.border))
                    .inner_margin(egui::Margin::symmetric(7, 8)),
            )
            .show(ui, |ui| {
                let scroll = sidebar::restored_scroll_area(
                    ui,
                    "sidebar_left",
                    egui::ScrollArea::vertical()
                        .id_salt("tool_scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden),
                )
                .show(ui, |ui| {
                    #[derive(Clone, Copy)]
                    enum Tile {
                        Tool(Tool),
                        MakeComponent,
                        ZoomExtents,
                        PreviousView,
                    }

                    let groups: &[&[Tile]] = &[
                        &[
                            Tile::Tool(Tool::Select),
                            Tile::MakeComponent,
                            Tile::Tool(Tool::Paint),
                            Tile::Tool(Tool::Erase),
                        ],
                        &[
                            Tile::Tool(Tool::Line),
                            Tile::Tool(Tool::Freehand),
                            Tile::Tool(Tool::Rectangle),
                            Tile::Tool(Tool::Circle),
                            Tile::Tool(Tool::Polygon),
                            Tile::Tool(Tool::Sphere),
                            Tile::Tool(Tool::Cylinder),
                            Tile::Tool(Tool::Prism),
                            Tile::Tool(Tool::Frustum),
                            Tile::Tool(Tool::NurbsSurface),
                        ],
                        &[
                            Tile::Tool(Tool::Move),
                            Tile::Tool(Tool::PushPull),
                            Tile::Tool(Tool::Rotate),
                            Tile::Tool(Tool::Scale),
                            Tile::Tool(Tool::Offset),
                            Tile::Tool(Tool::Flip),
                        ],
                        &[
                            Tile::Tool(Tool::TapeMeasure),
                            Tile::Tool(Tool::Dimensions),
                            Tile::Tool(Tool::Protractor),
                            Tile::Tool(Tool::Text),
                            Tile::Tool(Tool::Image),
                        ],
                        &[
                            Tile::Tool(Tool::Orbit),
                            Tile::Tool(Tool::Pan),
                            Tile::Tool(Tool::Zoom),
                            Tile::ZoomExtents,
                            Tile::PreviousView,
                            Tile::Tool(Tool::Walk),
                        ],
                        &[
                            Tile::Tool(Tool::OuterShell),
                            Tile::Tool(Tool::Union),
                            Tile::Tool(Tool::Intersect),
                            Tile::Tool(Tool::Trim),
                            Tile::Tool(Tool::Split),
                        ],
                    ];

                    ui.spacing_mut().item_spacing = egui::vec2(4., 4.);
                    for (group_index, group) in groups.iter().enumerate() {
                        if group_index > 0 {
                            ui.add_space(2.);
                            ui.separator();
                            ui.add_space(2.);
                        }
                        for row in group.chunks(2) {
                            ui.horizontal(|ui| {
                                for &tile in row {
                                    match tile {
                                        Tile::Tool(tool) => {
                                            let active = self.tool == tool;
                                            let (rect, response) = ui.allocate_exact_size(
                                                egui::vec2(38., 34.),
                                                Sense::click(),
                                            );
                                            response.widget_info(|| {
                                                egui::WidgetInfo::selected(
                                                    egui::Role::RadioButton,
                                                    true,
                                                    active,
                                                    tool.label(),
                                                )
                                            });
                                            if active {
                                                ui.painter().rect(
                                                    rect,
                                                    5,
                                                    colors.selected,
                                                    Stroke::new(1.5, colors.accent),
                                                    egui::StrokeKind::Inside,
                                                );
                                            } else if response.hovered() {
                                                ui.painter().rect_filled(rect, 5, colors.hovered);
                                            }
                                            icons::ui_tool(ui.painter(), rect.shrink(6.), tool);
                                            if tool == Tool::Polygon {
                                                response.context_menu(|ui| {
                                                    ui.text_label(tr!("app.polygon_sides"));
                                                    ui.add(
                                                        egui::DragValue::new(&mut self.polygon_sides)
                                                            .range(3..=64),
                                                    );
                                                });
                                            }
                                            if self.tool_tooltip(response, tool).clicked() {
                                                if tool.is_solid() {
                                                    self.start_solid_tool(tool, &ctx);
                                                } else {
                                                    self.set_tool(tool);
                                                }
                                            }
                                        }
                                        Tile::MakeComponent => {
                                            let enabled = !self.selected.is_empty()
                                                && !self.doc.model.selection_protected(&self.selected);
                                            let (rect, response) = ui.allocate_exact_size(
                                                egui::vec2(38., 34.),
                                                if enabled { Sense::click() } else { Sense::hover() },
                                            );
                                            response.widget_info(|| {
                                                egui::WidgetInfo::labeled(
                                                    egui::Role::Button,
                                                    enabled,
                                                    tr!("context_menu.create_component"),
                                                )
                                            });
                                            if response.hovered() && enabled {
                                                ui.painter().rect_filled(rect, 5, colors.hovered);
                                            }
                                            icons::line_icon(
                                                ui.painter(),
                                                rect.center(),
                                                "component",
                                                if enabled {
                                                    colors.ink
                                                } else {
                                                    colors.muted.gamma_multiply(0.4)
                                                },
                                            );
                                            if response
                                                .on_hover_text(format!(
                                                    "{} (G)",
                                                    tr!("context_menu.create_component")
                                                ))
                                                .clicked()
                                                && enabled
                                            {
                                                self.context_action(&ctx, ContextAction::Component);
                                            }
                                        }
                                        Tile::ZoomExtents => {
                                            let (rect, response) = ui.allocate_exact_size(
                                                egui::vec2(38., 34.),
                                                Sense::click(),
                                            );
                                            if response.hovered() {
                                                ui.painter().rect_filled(rect, 5, colors.hovered);
                                            }
                                            icons::line_icon(
                                                ui.painter(),
                                                rect.center(),
                                                "zoom_extents",
                                                colors.ink,
                                            );
                                            if response
                                                .on_hover_text(format!(
                                                    "{} (Shift+Z)",
                                                    tr!("app.zoom_extents")
                                                ))
                                                .clicked()
                                            {
                                                self.fit(&ctx);
                                            }
                                        }
                                        Tile::PreviousView => {
                                            let enabled = !self.camera_back.is_empty();
                                            let (rect, response) = ui.allocate_exact_size(
                                                egui::vec2(38., 34.),
                                                if enabled { Sense::click() } else { Sense::hover() },
                                            );
                                            if response.hovered() && enabled {
                                                ui.painter().rect_filled(rect, 5, colors.hovered);
                                            }
                                            icons::line_icon(
                                                ui.painter(),
                                                rect.center(),
                                                "camera_previous",
                                                if enabled {
                                                    colors.ink
                                                } else {
                                                    colors.muted.gamma_multiply(0.4)
                                                },
                                            );
                                            if response
                                                .on_hover_text(format!(
                                                    "{} (Alt+←)",
                                                    tr!("app.camera_previous")
                                                ))
                                                .clicked()
                                                && enabled
                                            {
                                                self.camera_previous(&ctx);
                                            }
                                        }
                                    }
                                }
                            });
                        }
                    }
                });
                sidebar::remember_scroll(ui.ctx(), "sidebar_left", scroll.state.clamped_offset());
            });
    }
}
