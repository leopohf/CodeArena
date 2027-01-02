//! "IA": the provider, its settings and its key.

use codearena_core::ai::api::KeyStatus;
use codearena_core::ai::settings::{AiConfig, Provider};
use codearena_core::error::AppResult;
use gpui_kit::component::input::{Input, InputContentType, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::component::IndexPath;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{button, field, field_label, heading, hint, list, status, Saved};
use crate::backend::Backend;
use crate::components::choice::{choice, Choice};
use crate::logic::ai::{is_plain_success, model_error, parse_temperature, settings_for};
use crate::theme::tokens;

type Message = Result<SharedString, SharedString>;

/// The form is a draft: it starts from the saved settings and does not follow
/// them afterwards.
pub struct AiSection {
    saved: Saved,
    provider: Provider,
    providers: Entity<SelectState<Vec<Choice<Provider>>>>,
    model: Entity<InputState>,
    base_url: Entity<InputState>,
    temperature: Entity<InputState>,
    /// What the student types; a saved key never comes back from the keychain.
    key: Entity<InputState>,
    keys: KeyStatus,
    save_message: Option<Message>,
    key_message: Option<Message>,
    test_message: Option<Message>,
    testing: bool,
    _changes: Vec<Subscription>,
}

impl AiSection {
    pub fn new(saved: Saved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ai = saved.config.read(cx).ai.clone();
        let providers = cx.new(|cx| {
            let providers = vec![
                choice("Anthropic", Provider::Anthropic),
                choice(
                    "Compatible con OpenAI (Ollama, LM Studio…)",
                    Provider::Openai,
                ),
            ];
            let row = usize::from(ai.provider == Provider::Openai);
            SelectState::new(providers, Some(IndexPath::new(row)), window, cx)
        });
        let [model, base_url, temperature] =
            std::array::from_fn(|_| cx.new(|cx| InputState::new(window, cx)));
        let key = cx.new(|cx| InputState::new(window, cx).masked(true));
        let mut _changes = vec![
            cx.subscribe_in(&providers, window, |this, _, event, window, cx| {
                let SelectEvent::Confirm(Some(provider)) = event else {
                    return;
                };
                if *provider != this.provider {
                    this.change_provider(*provider, window, cx);
                }
            }),
            // Its text decides whether "Guardar clave" is enabled.
            cx.observe(&key, |_, _, cx| cx.notify()),
        ];
        for input in [&model, &base_url, &temperature] {
            _changes.push(cx.subscribe(input, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.save_message = None;
                    cx.notify();
                }
            }));
        }
        let mut section = Self {
            saved,
            provider: ai.provider,
            providers,
            model,
            base_url,
            temperature,
            key,
            keys: KeyStatus {
                anthropic: false,
                openai: false,
            },
            save_message: None,
            key_message: None,
            test_message: None,
            testing: false,
            _changes,
        };
        section.fill(&ai, window, cx);
        section.refresh_keys(window, cx);
        section
    }

    fn has_key(&self) -> bool {
        match self.provider {
            Provider::Anthropic => self.keys.anthropic,
            Provider::Openai => self.keys.openai,
        }
    }

    fn fill(&mut self, ai: &AiConfig, window: &mut Window, cx: &mut Context<Self>) {
        let defaults = settings_for(ai.provider);
        let model_hint = if defaults.model.is_empty() {
            "Nombre del modelo".to_string()
        } else {
            defaults.model
        };
        let temperature = ai.temperature.map(|t| t.to_string()).unwrap_or_default();
        for (input, value, placeholder) in [
            (&self.model, &ai.model, model_hint),
            (&self.base_url, &ai.base_url, defaults.base_url),
            (
                &self.temperature,
                &temperature,
                "Vacío = la del proveedor".into(),
            ),
        ] {
            input.update(cx, |input, cx| {
                input.set_value(value, window, cx);
                input.set_placeholder(placeholder, window, cx);
            });
        }
    }

    fn change_provider(&mut self, provider: Provider, window: &mut Window, cx: &mut Context<Self>) {
        self.provider = provider;
        let saved = self.saved.config.read(cx).ai.clone();
        let ai = if saved.provider == provider {
            saved
        } else {
            settings_for(provider)
        };
        self.fill(&ai, window, cx);
        self.clear_key(window, cx);
        self.save_message = None;
        self.key_message = None;
        self.test_message = None;
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fill(&settings_for(self.provider), window, cx);
        self.save_message = None;
        cx.notify();
    }

    /// The form, checked for what the backend cannot explain nicely.
    fn draft(&self, cx: &App) -> Result<AiConfig, &'static str> {
        let model = self.model.read(cx).value();
        let mut temperature = None;
        if self.provider == Provider::Openai {
            if let Some(error) = model_error(&model) {
                return Err(error);
            }
            temperature = parse_temperature(&self.temperature.read(cx).value())?;
        }
        Ok(AiConfig {
            provider: self.provider,
            model: model.trim().to_string(),
            base_url: self.base_url.read(cx).value().trim().to_string(),
            temperature,
        })
    }

    /// Saves the form and tells whether it worked.
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        cx.notify();
        self.test_message = None;
        self.save_message = None;
        let ai = match self.draft(cx) {
            Ok(ai) => ai,
            Err(error) => {
                self.save_message = Some(Err(error.into()));
                return Task::ready(false);
            }
        };
        let saving = Backend::call(cx, |core| async move { core.set_ai(ai).await });
        let storing = self.saved.store(saving, window, cx);
        cx.spawn(async move |this, cx| {
            let result = storing.await;
            let ok = result.is_ok();
            _ = this.update(cx, |this, cx| {
                this.save_message = Some(result.map(|()| "Guardado".into()));
                cx.notify();
            });
            ok
        })
    }

    /// Tests the saved settings, so unsaved edits are saved first.
    fn test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.testing = true;
        let saving = self.save(window, cx);
        cx.spawn(async move |this, cx| {
            let result = if saving.await {
                let testing = this.update(cx, |_, cx| {
                    Backend::call(cx, |core| async move { core.test_ai_connection().await })
                })?;
                Some(testing.await)
            } else {
                None
            };
            this.update(cx, |this, cx| {
                this.testing = false;
                this.test_message = result.map(|result| match result {
                    Ok(text) if is_plain_success(&text) => Ok(format!("✓ {text}").into()),
                    Ok(text) => Ok(text.into()),
                    Err(e) => Err(e.to_string().into()),
                });
                cx.notify();
            })
        })
        .detach();
    }

    fn clear_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        // Also forgets the undo history of the field.
        self.key.update(cx, |key, cx| key.set_value("", window, cx));
    }

    fn save_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (provider, key) = (self.provider, self.key.read(cx).value().to_string());
        self.clear_key(window, cx);
        let saving = Backend::call(cx, move |core| async move {
            core.set_ai_key(provider, key).await
        });
        self.finish_key(saving, "Clave guardada", window, cx);
    }

    fn delete_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let provider = self.provider;
        let deleting = Backend::call(
            cx,
            move |core| async move { core.delete_ai_key(provider).await },
        );
        self.finish_key(deleting, "Clave borrada", window, cx);
    }

    fn finish_key(
        &mut self,
        work: Task<AppResult<()>>,
        done: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.key_message = None;
        self.test_message = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = work.await;
            this.update_in(cx, |this, window, cx| {
                this.key_message = Some(match result {
                    Ok(()) => Ok(done.into()),
                    Err(e) => Err(e.to_string().into()),
                });
                this.refresh_keys(window, cx);
                cx.notify();
            })
        })
        .detach();
    }

    fn refresh_keys(&self, window: &mut Window, cx: &mut Context<Self>) {
        let reading = Backend::call(cx, |core| async move { core.ai_key_status().await });
        cx.spawn_in(window, async move |this, cx| {
            let result = reading.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(keys) => this.keys = keys,
                    Err(e) => this.key_message = Some(Err(e.to_string().into())),
                }
                cx.notify();
            })
        })
        .detach();
    }

    fn text_field(
        &self,
        id: &'static str,
        label: &'static str,
        input: &Entity<InputState>,
        cx: &App,
    ) -> Div {
        div()
            .mb(px(20.))
            .child(field_label(label, cx))
            .child(field(Input::new(input).id(id).aria_label(label), cx))
    }

    fn key_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let has_key = self.has_key();
        let empty = self.key.read(cx).value().trim().is_empty();
        self.key.update(cx, |key, cx| {
            let placeholder = if has_key {
                "Escribe una nueva para reemplazarla"
            } else {
                "Pega tu clave"
            };
            if key.presentation().placeholder() != placeholder {
                key.set_placeholder(placeholder, window, cx);
            }
        });
        div()
            .mt(px(24.))
            .mb(px(20.))
            .pt(px(20.))
            .border_t_1()
            .border_color(t.border)
            .child(field_label("Clave de API", cx))
            .child(
                Label::new(if has_key {
                    "Configurada"
                } else {
                    "Sin configurar"
                })
                .mb(px(10.))
                .text_size(px(13.))
                .text_color(if has_key { t.ok_text } else { t.text_muted }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(field(
                        Input::new(&self.key)
                            .id("ai-key")
                            .aria_label("Clave de API")
                            .content_type(InputContentType::Password),
                        cx,
                    ))
                    .child(
                        button("ai-key-save", "Guardar clave", cx)
                            .disabled(empty)
                            .on_click(cx.listener(|this, _, window, cx| this.save_key(window, cx))),
                    )
                    .child(
                        button("ai-key-delete", "Borrar clave", cx)
                            .disabled(!has_key)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.delete_key(window, cx)),
                            ),
                    ),
            )
            .children(
                self.key_message
                    .as_ref()
                    .map(|message| status("ai-key-status", message, t.text, cx)),
            )
    }
}

impl Render for AiSection {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        div()
            .child(heading("IA", 3))
            .child(
                Label::new(
                    "Para usar la IA conecta tu propio proveedor. La clave se guarda en el \
                     llavero del sistema y solo se usa desde este equipo.",
                )
                .mt(px(16.))
                .mb(px(20.))
                .text_color(t.text_muted),
            )
            .child(
                div()
                    .mb(px(20.))
                    .child(field_label("Proveedor", cx))
                    .child(list("ai-provider", "Proveedor", &self.providers, 360., cx)),
            )
            .child(self.text_field("ai-model", "Modelo", &self.model, cx))
            .child(
                div()
                    .mb(px(20.))
                    .child(field_label("Dirección del servidor", cx))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.))
                            .child(field(
                                Input::new(&self.base_url)
                                    .id("ai-url")
                                    .aria_label("Dirección del servidor"),
                                cx,
                            ))
                            .child(button("ai-reset", "Restablecer", cx).on_click(
                                cx.listener(|this, _, window, cx| this.reset(window, cx)),
                            )),
                    )
                    .child(
                        hint("La clave se envía a este servidor.", cx)
                            .mt(px(6.))
                            .text_size(px(12.)),
                    ),
            )
            .when(self.provider == Provider::Openai, |form| {
                form.child(self.text_field("ai-temperature", "Temperatura", &self.temperature, cx))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .mb(px(8.))
                    .child(
                        button("ai-save", "Guardar", cx)
                            .border_color(t.primary)
                            .bg(t.primary)
                            .text_color(t.on_primary)
                            .font_weight(FontWeight::SEMIBOLD)
                            .disabled(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save(window, cx).detach();
                            })),
                    )
                    .child(
                        button(
                            "ai-test",
                            if self.testing {
                                "Probando…"
                            } else {
                                "Probar conexión"
                            },
                            cx,
                        )
                        .disabled(self.testing)
                        .on_click(cx.listener(|this, _, window, cx| this.test(window, cx))),
                    ),
            )
            .children(
                self.save_message
                    .as_ref()
                    .map(|message| status("ai-save-status", message, t.text, cx)),
            )
            .children(
                self.test_message
                    .as_ref()
                    .map(|message| status("ai-test-status", message, t.text, cx)),
            )
            .child(self.key_field(window, cx))
    }
}
