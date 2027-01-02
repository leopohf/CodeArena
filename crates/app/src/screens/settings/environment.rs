//! "Entorno": whether the JDK and Node.js are ready, and the scripts that
//! check and install them.

use codearena_core::config::api::ToolKind;
use codearena_core::environment::detect::{EnvironmentStatus, ToolState, ToolStatus};
use codearena_core::environment::scripts::{Script, Target as Tools};
use gpui_kit::base::{Button, TestSupportExt as _};
use gpui_kit::component::dialog::Cancel;
use gpui_kit::component::label::Label;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{button, error_box, heading, Saved};
use crate::backend::Backend;
use crate::components::terminal::{Target, TerminalView};
use crate::logic::environment::state_label;
use crate::theme::tokens;

pub struct EnvironmentSection {
    saved: Saved,
    status: Option<EnvironmentStatus>,
    checking: bool,
    error: Option<SharedString>,
    /// What the student is asked to install, with the exact command.
    confirm: Option<(Tools, SharedString)>,
    terminal: Option<Entity<TerminalView>>,
    /// A script is running in `terminal`.
    running: bool,
    /// Takes the focus when the control that had it goes away.
    focus: FocusHandle,
    install_focus: FocusHandle,
    confirm_focus: FocusHandle,
    cancel_focus: FocusHandle,
    /// Of the dialog's content, where this section can be taller.
    scroll: ScrollHandle,
    check: Task<()>,
    _config_changes: Subscription,
}

impl EnvironmentSection {
    pub fn new(saved: Saved, scroll: ScrollHandle, cx: &mut Context<Self>) -> Self {
        let _config_changes = cx.observe(&saved.config, |this, _, cx| this.check(cx));
        let mut section = Self {
            saved,
            status: None,
            checking: false,
            error: None,
            confirm: None,
            terminal: None,
            running: false,
            focus: cx.focus_handle(),
            install_focus: cx.focus_handle(),
            confirm_focus: cx.focus_handle(),
            cancel_focus: cx.focus_handle(),
            scroll,
            check: Task::ready(()),
            _config_changes,
        };
        section.check(cx);
        section
    }

    /// The settings must stay open, or the script would lose its terminal.
    pub fn running(&self) -> bool {
        self.running
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        self.checking = true;
        self.error = None;
        cx.notify();
        let status = Backend::call(cx, |core| async move { core.environment_status().await });
        self.check = cx.spawn(async move |this, cx| {
            let status = status.await;
            _ = this.update(cx, |this, cx| {
                this.checking = false;
                match status {
                    Ok(status) => this.status = Some(status),
                    Err(e) => this.error = Some(e.to_string().into()),
                }
                cx.notify();
            });
        });
    }

    /// What is not ready, if anything.
    fn missing(&self) -> Option<Tools> {
        let status = self.status.as_ref()?;
        let java = status.java.state != ToolState::Ok;
        let node = status.node.state != ToolState::Ok;
        match (java, node) {
            (true, true) => Some(Tools::All),
            (true, false) => Some(Tools::Java),
            (false, true) => Some(Tools::Node),
            (false, false) => None,
        }
    }

    fn ask_install(&mut self, tools: Tools, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let command = Backend::core(cx).install_command(tools);
        self.confirm = Some((tools, command.into()));
        self.cancel_focus.focus(window, cx);
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn cancel_install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm = None;
        self.install_focus.focus(window, cx);
        cx.notify();
    }

    fn run(&mut self, script: Script, tool: Tools, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm = None;
        self.running = true;
        // Until the terminal takes it.
        self.focus.focus(window, cx);
        let section = cx.weak_entity();
        let finished = move |_, window: &mut Window, cx: &mut App| {
            _ = section.update(cx, |section, cx| section.finished(window, cx));
        };
        let target = Target::Script { script, tool };
        self.terminal = Some(cx.new(|cx| TerminalView::new(target, finished, window, cx)));
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn finished(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.running = false;
        // An ended terminal would keep Tab and Escape for itself.
        self.focus.focus(window, cx);
        self.check(cx);
    }

    fn close_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn pick(&mut self, tool: ToolKind, window: &mut Window, cx: &mut Context<Self>) {
        let storing = match tool {
            ToolKind::Java => self.saved.pick(
                true,
                |core, folder| async move { core.set_java_home(folder).await },
                window,
                cx,
            ),
            ToolKind::Node => self.saved.pick(
                false,
                |core, file| async move { core.set_node(file).await },
                window,
                cx,
            ),
        };
        self.store(storing, cx);
    }

    fn clear(&mut self, tool: ToolKind, window: &mut Window, cx: &mut Context<Self>) {
        let saving = Backend::call(
            cx,
            move |core| async move { core.clear_tool_path(tool).await },
        );
        let storing = self.saved.store(saving, window, cx);
        self.store(storing, cx);
    }

    /// Once saved, the change of the configuration checks the tools again.
    fn store(&mut self, storing: Task<Result<(), SharedString>>, cx: &mut Context<Self>) {
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            if let Err(e) = storing.await {
                _ = this.update(cx, |this, cx| {
                    this.error = Some(e);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn tool(&self, tool: ToolKind, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let mono = cx.theme().mono_font_family.clone();
        let status = self.status.as_ref();
        let config = self.saved.config.read(cx);
        let (name, pick_label, [id, pick_id, clear_id], status, chosen) = match tool {
            ToolKind::Java => (
                "Java (JDK)",
                "Usar otro JDK…",
                ["java", "java-pick", "java-clear"],
                status.map(|s| &s.java),
                config.java_home.is_some(),
            ),
            ToolKind::Node => (
                "Node.js",
                "Usar otro Node.js…",
                ["node", "node-pick", "node-clear"],
                status.map(|s| &s.node),
                config.node_path.is_some(),
            ),
        };
        div()
            .id(id)
            .role(Role::ListItem)
            .aria_label(name)
            .px(px(16.))
            .py(px(14.))
            .border_1()
            .border_color(t.border)
            .rounded(px(8.))
            .bg(t.bg)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(text("name", name, 14., t.text).font_weight(FontWeight::SEMIBOLD))
                    .map(|head| match status {
                        Some(status) => {
                            head.child(badge(status, cx))
                                .children(status.version.clone().map(|version| {
                                    text("version", version, 13., t.text_soft)
                                        .font_family(mono.clone())
                                }))
                        }
                        None => head.child(text("checking", "Comprobando…", 13., t.text_muted)),
                    }),
            )
            .when_some(status, |item, status| {
                item.when(status.state != ToolState::Ok, |item| {
                    item.child(text("message", status.message.clone(), 14., t.text_soft).mt(px(8.)))
                })
                .children(status.path.clone().map(|path| {
                    text("path", path, 12., t.text_muted)
                        .mt(px(8.))
                        .font_family(mono.clone())
                }))
            })
            .when(matches!(tool, ToolKind::Node), |item| {
                item.child(typescript_note(mono, cx))
            })
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .mt(px(8.))
                    .child(
                        link(pick_id, pick_label, cx)
                            .bg(t.bg)
                            .disabled(self.running)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.pick(tool, window, cx);
                            })),
                    )
                    .when(chosen, |actions| {
                        actions.child(
                            link(clear_id, "Quitar ruta elegida", cx)
                                .bg(t.bg)
                                .disabled(self.running)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.clear(tool, window, cx);
                                })),
                        )
                    }),
            )
    }

    fn actions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let check = if self.checking {
            "Comprobando…"
        } else {
            "Comprobar de nuevo"
        };
        div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(
                button("environment-check", check, cx)
                    .disabled(self.checking || self.running)
                    .on_click(cx.listener(|this, _, _, cx| this.check(cx))),
            )
            .when_some(self.missing(), |actions, tools| {
                actions.child(
                    primary("environment-install", "Instalar…", cx)
                        .track_focus(&self.install_focus)
                        .disabled(self.checking || self.running)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.ask_install(tools, window, cx);
                        })),
                )
            })
            .child(
                button(
                    "environment-terminal",
                    "Ver comprobación en el terminal",
                    cx,
                )
                .disabled(self.running)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.run(Script::Check, Tools::All, window, cx);
                })),
            )
    }

    fn confirmation(
        &self,
        tools: Tools,
        command: SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = tokens(cx);
        let title = "¿Instalar lo que falta?";
        let description =
            "Se ejecutará este comando en un terminal. Si pide tu contraseña, escríbela allí.";
        div()
            .id("install-confirm")
            .test_support()
            .role(Role::AlertDialog)
            .aria_label(title)
            .aria_description(description)
            .track_focus(&self.confirm_focus)
            // Escape here closes the confirmation, not the settings.
            .on_action(cx.listener(|this, _: &Cancel, window, cx| {
                this.cancel_install(window, cx);
            }))
            .mt(px(16.))
            .p(px(16.))
            .border_1()
            .border_color(t.warn)
            .rounded(px(8.))
            .bg(t.surface_raised)
            .child(heading(title, 4))
            .child(
                text("install-description", description, 14., t.text_soft)
                    .mt(px(8.))
                    .mb(px(10.)),
            )
            .child(
                text("install-command", command, 12., t.text)
                    .mb(px(14.))
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(8.))
                    .bg(t.terminal_bg)
                    .font_family(cx.theme().mono_font_family.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .child(
                        button("install-cancel", "Cancelar", cx)
                            .track_focus(&self.cancel_focus)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_install(window, cx)),
                            ),
                    )
                    .child(primary("install-run", "Ejecutar", cx).on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.run(Script::Install, tools, window, cx);
                        },
                    ))),
            )
    }
}

impl Render for EnvironmentSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .id("environment")
            .track_focus(&self.focus)
            .child(div().h(px(16.)))
            .child(heading("Entorno", 3))
            .child(
                text(
                    "environment-intro",
                    "CodeArena usa el JDK (Java 17 o superior) y Node.js (22.18 o superior) \
                     instalados en tu equipo para ejecutar tus soluciones.",
                    14.,
                    t.text_muted,
                )
                .my(px(16.)),
            )
            .children(self.error.clone().map(|error| error_box(error, cx)))
            .child(
                div()
                    .id("environment-tools")
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .mb(px(16.))
                    .child(self.tool(ToolKind::Java, cx))
                    .child(self.tool(ToolKind::Node, cx)),
            )
            .child(self.actions(cx))
            .when_some(self.confirm.clone(), |section, (tools, command)| {
                section.child(self.confirmation(tools, command, cx))
            })
            .when_some(self.terminal.clone(), |section, terminal| {
                section
                    .child(
                        div()
                            .id("environment-output")
                            // The wheel moves the terminal, not also the settings.
                            .occlude()
                            .h(px(320.))
                            .mt(px(16.))
                            .mb(px(8.))
                            .border_1()
                            .border_color(t.border)
                            .rounded(px(8.))
                            .overflow_hidden()
                            .bg(t.terminal_bg)
                            .child(terminal),
                    )
                    .when(!self.running, |section| {
                        section.child(
                            div().flex().child(
                                link("environment-terminal-close", "Cerrar terminal", cx)
                                    .bg(t.surface)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.close_terminal(window, cx);
                                    })),
                            ),
                        )
                    })
            })
    }
}

fn badge(status: &ToolStatus, cx: &App) -> impl IntoElement {
    let t = tokens(cx);
    let (background, color) = match status.state {
        ToolState::Ok => (t.ok_bg, t.ok_text),
        ToolState::Outdated => (t.warn_bg, t.warn_text),
        ToolState::Missing => (t.err_bg, t.err_text),
    };
    text("state", state_label(status.state), 12., color)
        .flex_none()
        .px(px(10.))
        .py(px(2.))
        .rounded_full()
        .bg(background)
        .font_weight(FontWeight::SEMIBOLD)
}

/// One sentence for screen readers, with the keywords in the code font.
fn typescript_note(mono: SharedString, cx: &App) -> impl IntoElement {
    let before = "Node ejecuta TypeScript sin compilarlo: no comprueba los tipos y no admite ";
    let code = |word: &'static str| {
        div()
            .font_family(mono.clone())
            .text_size(px(12.))
            .child(word)
    };
    div()
        .id("node-note")
        .role(Role::Label)
        .aria_value(format!("{before}enum ni namespace."))
        .flex()
        .flex_wrap()
        .items_baseline()
        .mt(px(8.))
        .text_size(px(13.))
        .text_color(tokens(cx).text_muted)
        .child(before)
        .child(code("enum"))
        .child(" ni ")
        // Together, or the full stop could start a line.
        .child(
            div()
                .flex()
                .items_baseline()
                .child(code("namespace"))
                .child("."),
        )
}

fn text(
    id: &'static str,
    text: impl Into<SharedString>,
    size: f32,
    color: impl Into<Hsla>,
) -> Label {
    Label::new(text)
        .id(id)
        .text_size(px(size))
        .line_height(relative(1.21))
        .text_color(color)
}

fn primary(id: &'static str, label: &'static str, cx: &App) -> Button {
    let t = tokens(cx);
    button(id, label, cx)
        .border_color(t.primary)
        .bg(t.primary)
        .text_color(t.on_primary)
        .font_weight(FontWeight::SEMIBOLD)
}

/// A button that looks like a link. It needs a background, for its outline.
fn link(id: &'static str, label: &'static str, cx: &App) -> Button {
    button(id, label, cx)
        .min_h(px(0.))
        .px(px(0.))
        .py(px(4.))
        .border_0()
        .rounded(px(0.))
        .text_color(tokens(cx).link)
        .text_size(px(13.))
        .line_height(relative(1.21))
        .font_weight(FontWeight::NORMAL)
        .hover(|style| style.underline())
}
