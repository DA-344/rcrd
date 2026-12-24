//! Request description and rate limit bucket keys.

use std::fmt::Display;
use std::path::Path;

pub use reqwest::Method;
use serde::Serialize;

use crate::internal::error::Result;

/// A file that is uploaded with a request.
#[derive(Debug, Clone)]
pub struct FileUpload {
    /// The name of the file.
    pub filename: String,
    /// The contents of the file.
    pub data: Vec<u8>,
    /// The media type of the file. Discord detects it if it is not set.
    pub content_type: Option<String>,
}

impl FileUpload {
    /// Creates a file from its name and contents.
    pub fn new(filename: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        Self {
            filename: filename.into(),
            data: data.into(),
            content_type: None,
        }
    }

    /// Sets the media type of the file.
    pub fn content_type(mut self, mime: impl Into<String>) -> Self {
        self.content_type = Some(mime.into());
        self
    }

    /// Reads a file from disk.
    pub fn from_path(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let path = path.as_ref();
        let data = std::fs::read(path)?;
        let filename = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        Ok(Self::new(filename, data))
    }
}

/// The names used for files in an upload.
#[derive(Debug, Clone, Copy)]
pub enum FileField {
    /// The files are called ``files[0]``, ``files[1]`` and so on.
    Indexed,
    /// The file has the given name.
    Named(&'static str),
}

/// The body of a request.
#[derive(Debug, Clone, Default)]
pub enum Body {
    /// The request does not have a body.
    #[default]
    Empty,
    /// The body is JSON.
    Json(Vec<u8>),
    /// The body is a form that contains files.
    Multipart {
        /// The JSON parameters of the request.
        payload_json: Option<Vec<u8>>,
        /// The other fields of the form.
        fields: Vec<(String, String)>,
        /// The files to upload.
        files: Vec<FileUpload>,
        /// The names used for the files.
        file_field: FileField,
    },
}

/// A request to the HTTP API.
#[derive(Debug, Clone)]
pub struct Request {
    /// The HTTP method.
    pub method: Method,
    /// The path of the request, such as ``/channels/123/messages``.
    pub path: String,
    /// The query parameters.
    pub query: Vec<(String, String)>,
    /// The body of the request.
    pub body: Body,
    /// Headers that are not set by the client itself.
    pub headers: Vec<(&'static str, String)>,
    /// The reason that shows up on the audit log.
    pub reason: Option<String>,
    /// Whether the request is sent with the client's token.
    pub authenticated: bool,
    /// Whether the request can be sent again if Discord might have received it, which is the case
    /// after a timeout or a server error. Every method except POST is retried by default.
    pub retry: bool,
}

impl Request {
    /// Creates a request to the given path.
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            retry: method != Method::POST,
            method,
            path: path.into(),
            query: Vec::new(),
            body: Body::Empty,
            headers: Vec::new(),
            reason: None,
            authenticated: true,
        }
    }

    /// Creates a GET request.
    pub fn get(path: impl Into<String>) -> Self {
        Self::new(Method::GET, path)
    }

    /// Creates a POST request.
    pub fn post(path: impl Into<String>) -> Self {
        Self::new(Method::POST, path)
    }

    /// Creates a PATCH request.
    pub fn patch(path: impl Into<String>) -> Self {
        Self::new(Method::PATCH, path)
    }

    /// Creates a PUT request.
    pub fn put(path: impl Into<String>) -> Self {
        Self::new(Method::PUT, path)
    }

    /// Creates a DELETE request.
    pub fn delete(path: impl Into<String>) -> Self {
        Self::new(Method::DELETE, path)
    }

    /// Adds a query parameter.
    pub fn query(mut self, key: &str, value: impl Display) -> Self {
        self.query.push((key.to_owned(), value.to_string()));
        self
    }

    /// Adds a query parameter if it has a value.
    pub fn query_opt<V: Display>(self, key: &str, value: Option<V>) -> Self {
        match value {
            Some(value) => self.query(key, value),
            None => self,
        }
    }

    /// Sets the JSON body.
    pub fn json<T: Serialize + ?Sized>(mut self, body: &T) -> Result<Self> {
        self.body = Body::Json(serde_json::to_vec(body)?);
        Ok(self)
    }

    /// Sets the JSON body along with files to upload. The request is sent as
    /// ``multipart/form-data`` if there are any files.
    pub fn json_with_files<T: Serialize + ?Sized>(
        mut self,
        body: &T,
        files: Vec<FileUpload>,
    ) -> Result<Self> {
        if files.is_empty() {
            return self.json(body);
        }
        self.body = Body::Multipart {
            payload_json: Some(serde_json::to_vec(body)?),
            fields: Vec::new(),
            files,
            file_field: FileField::Indexed,
        };
        Ok(self)
    }

    /// Adds a header, whose name must be in lowercase.
    pub fn header(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    /// Sets the reason that shows up on the audit log.
    pub fn reason(mut self, reason: Option<impl Into<String>>) -> Self {
        self.reason = reason.map(Into::into);
        self
    }

    /// Sets whether the request can be sent again if Discord might have received it. Requests that
    /// create something should not be, as it could be created twice.
    pub fn retry(mut self, retry: bool) -> Self {
        self.retry = retry;
        self
    }

    /// Sends the request without the bot token.
    pub fn unauthenticated(mut self) -> Self {
        self.authenticated = false;
        self
    }
}

// Rate limits are tracked separately for each channel, guild and webhook, so their IDs are kept as
// the major parameter.
pub(crate) fn bucket_key(method: &Method, path: &str) -> (String, String) {
    let path = path.split('?').next().unwrap_or_default().trim_matches('/');
    let segments: Vec<&str> = path.split('/').collect();
    let mut route = format!("{} ", method.as_str());
    let mut major = String::new();
    let mut i = 0;

    while i < segments.len() {
        let segment = segments[i];
        let previous = if i > 0 { segments[i - 1] } else { "" };
        route.push('/');

        let numeric = !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit());
        if numeric
            && major.is_empty()
            && matches!(
                previous,
                "channels" | "guilds" | "webhooks" | "interactions"
            )
        {
            major = format!("{previous}:{segment}");
            route.push_str("{major}");
            if matches!(previous, "webhooks" | "interactions")
                && let Some(token) = segments.get(i + 1)
            {
                major.push(':');
                major.push_str(token);
                route.push_str("/{token}");
                i += 2;
                continue;
            }
        } else if numeric {
            route.push_str("{id}");
        } else if previous == "reactions" {
            route.push_str("{emoji}");
        } else if matches!(previous, "invites" | "templates") {
            route.push_str("{code}");
        } else if previous == "activity-instances" {
            route.push_str("{instance}");
        } else {
            route.push_str(segment);
        }
        i += 1;
    }

    (route, major)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_keys() {
        assert_eq!(
            bucket_key(&Method::GET, "/channels/123/messages/456"),
            (
                "GET /channels/{major}/messages/{id}".into(),
                "channels:123".into()
            )
        );
        assert_eq!(
            bucket_key(
                &Method::PUT,
                "/channels/1/messages/2/reactions/%F0%9F%94%A5/@me"
            ),
            (
                "PUT /channels/{major}/messages/{id}/reactions/{emoji}/@me".into(),
                "channels:1".into()
            )
        );
        assert_eq!(
            bucket_key(&Method::POST, "/webhooks/9/tok-en?wait=true"),
            (
                "POST /webhooks/{major}/{token}".into(),
                "webhooks:9:tok-en".into()
            )
        );
        assert_eq!(
            bucket_key(&Method::GET, "/guilds/7/members/8"),
            ("GET /guilds/{major}/members/{id}".into(), "guilds:7".into())
        );
        assert_eq!(
            bucket_key(&Method::POST, "/interactions/9/tok-en/callback"),
            (
                "POST /interactions/{major}/{token}/callback".into(),
                "interactions:9:tok-en".into()
            )
        );
        assert_eq!(bucket_key(&Method::GET, "/users/@me").1, "");
        assert_eq!(
            bucket_key(&Method::GET, "/invites/abc").0,
            "GET /invites/{code}"
        );
    }
}
