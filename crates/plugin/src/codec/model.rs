use super::Wire;
use super::fields::{Fields, field, get, pairs, pairs_of};
use json::Value;
use sdk::{Call, Capabilities, Config, Hit, Model, Page, Plan, Platform, Settings, Tokens, Window};

impl Wire for Capabilities {
    fn put(&self) -> Value {
        Fields::new()
            .with("reasoning", &self.reasoning)
            .with("adaptive_thinking", &self.adaptive_thinking)
            .with("max_output_tokens", &self.max_output_tokens)
            .with("auto_compact_token_limit", &self.auto_compact_token_limit)
            .with(
                "effective_context_window_percent",
                &self.effective_context_window_percent,
            )
            .with("reasoning_levels", &self.reasoning_levels)
            .with("endpoints", &self.endpoints)
            .with("bytes", &self.bytes)
            .with("complete", &self.complete)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Capabilities {
            reasoning: get(value, "reasoning")?,
            adaptive_thinking: get(value, "adaptive_thinking")?,
            max_output_tokens: get(value, "max_output_tokens")?,
            auto_compact_token_limit: get(value, "auto_compact_token_limit")?,
            effective_context_window_percent: get(value, "effective_context_window_percent")?,
            reasoning_levels: get(value, "reasoning_levels")?,
            endpoints: get(value, "endpoints")?,
            bytes: get(value, "bytes")?,
            complete: get(value, "complete")?,
        })
    }
}

impl Wire for Model {
    fn put(&self) -> Value {
        Fields::new()
            .with("id", &self.id)
            .with("label", &self.label)
            .with("provider", &self.provider)
            .with("window", &self.window)
            .with("capabilities", &self.capabilities)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Model {
            id: get(value, "id")?,
            label: get(value, "label")?,
            provider: get(value, "provider")?,
            window: get(value, "window")?,
            capabilities: get(value, "capabilities")?,
        })
    }
}

impl Wire for Tokens {
    fn put(&self) -> Value {
        Fields::new()
            .with("access_token", &self.access_token)
            .with("refresh_token", &self.refresh_token)
            .with("account_id", &self.account_id)
            .with("expires_at", &self.expires_at)
            .with("email", &self.email)
            .with("subject", &self.subject)
            .with("client", &self.client)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Tokens {
            access_token: get(value, "access_token")?,
            refresh_token: get(value, "refresh_token")?,
            account_id: get(value, "account_id")?,
            expires_at: get(value, "expires_at")?,
            email: get(value, "email")?,
            subject: get(value, "subject")?,
            client: get(value, "client")?,
        })
    }
}

impl Wire for Config {
    fn put(&self) -> Value {
        Fields::new()
            .with("api_key", &self.api_key)
            .with("base_url", &self.base_url)
            .with("method", &self.method)
            .with("auth", &self.auth)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Config {
            api_key: get(value, "api_key")?,
            base_url: get(value, "base_url")?,
            method: get(value, "method")?,
            auth: get(value, "auth")?,
        })
    }
}

impl Wire for Call {
    fn put(&self) -> Value {
        Fields::new()
            .with("url", &self.url)
            .value("headers", pairs(&self.headers))
            .with("body", &self.body)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Call {
            url: get(value, "url")?,
            headers: pairs_of(field(value, "headers"))?,
            body: get(value, "body")?,
        })
    }
}

impl Wire for Window {
    fn put(&self) -> Value {
        Fields::new()
            .with("id", &self.id)
            .with("label", &self.label)
            .with("used_percent", &self.used_percent)
            .with("resets_at", &self.resets_at)
            .with("starts_at", &self.starts_at)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Window {
            id: get(value, "id")?,
            label: get(value, "label")?,
            used_percent: get(value, "used_percent")?,
            resets_at: get(value, "resets_at")?,
            starts_at: get(value, "starts_at")?,
        })
    }
}

impl Wire for Plan {
    fn put(&self) -> Value {
        Fields::new()
            .with("plan", &self.plan)
            .with("windows", &self.windows)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Plan {
            plan: get(value, "plan")?,
            windows: get(value, "windows")?,
        })
    }
}

impl Wire for Page {
    fn put(&self) -> Value {
        Fields::new()
            .with("models", &self.models)
            .with("next", &self.next)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Page {
            models: get(value, "models")?,
            next: get(value, "next")?,
        })
    }
}

impl Wire for Hit {
    fn put(&self) -> Value {
        Fields::new()
            .with("title", &self.title)
            .with("url", &self.url)
            .with("snippet", &self.snippet)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Hit {
            title: get(value, "title")?,
            url: get(value, "url")?,
            snippet: get(value, "snippet")?,
        })
    }
}

impl Wire for Settings {
    fn put(&self) -> Value {
        pairs(self.pairs())
    }

    fn take(value: &Value) -> Result<Self, String> {
        let pairs = pairs_of(value)?;
        Ok(pairs
            .iter()
            .fold(Settings::default(), |settings, (key, value)| {
                settings.with(key, value)
            }))
    }
}

impl Wire for Platform {
    fn put(&self) -> Value {
        Fields::new()
            .with("os", &self.os)
            .with("arch", &self.arch)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Platform {
            os: get(value, "os")?,
            arch: get(value, "arch")?,
        })
    }
}
