// Derived from spring-boot/spring-boot-project/spring-boot/src/main/java/org/springframework/boot/context/config/{LocationResourceLoader,StandardConfigDataResource}.java
// at 7d7b3ac12735161f9c096ce6cb415bdd9fc4a0f4, and from
// spring-framework/spring-core/src/main/java/org/springframework/core/io/{DefaultResourceLoader,ClassPathResource,UrlResource,FileUrlResource,FileSystemResource}.java
// and .../util/ResourceUtils.java at 6214eae8bd02c2ed7ab382bb8d16a9cc6de49522.
// Original work Copyright 2002-present the original author or authors, licensed under the
// Apache License, Version 2.0.
// Modified by the Frevo authors: the resource hierarchy is one enum over the four kinds config
// data meets, the class path is the three embedded packaged files then `/app/extra-classes/`,
// and absolute paths resolve beneath `FREVO_CONFIG_TEST_ROOT` when it is set.

//! Resources as Spring's `DefaultResourceLoader` hands them to config data loading
//! (design.md section 3.2, section 11).
//!
//! - `classpath:` is the starter's class path in the image: the three packaged files,
//!   embedded from `crates/frevo-config/packaged/` (config.source.001), then the
//!   directory `/app/extra-classes/`, the last entry of the ENTRYPOINT's `loader.path`.
//!   The first match wins (config.source.017, .030).
//! - `file:` URLs and plain paths are files, a relative path against the working
//!   directory (`user.dir`).
//! - Any other URL protocol Java knows (`http:`, `jar:`, …) is a URL resource, which
//!   Frevo does not read (`tasks/blockers.md`, task 11 findings).
//!
//! Paths are carried as Java's `File` prints them, as if the file system root were `/`;
//! only reading and listing map an absolute path beneath the test root
//! ([`FileSystem::physical`]).

use std::path::PathBuf;

use super::error::ConfigDataFailure;
use super::location::{clean_path, is_line_terminator};
use crate::exception::JavaException;

/// The packaged files, byte-identical to `WEB-INF/classes/` in the pinned image.
const PACKAGED: [(&str, &[u8]); 3] = [
    (
        "application.yaml",
        include_bytes!("../../packaged/application.yaml"),
    ),
    (
        "application-cds.yaml",
        include_bytes!("../../packaged/application-cds.yaml"),
    ),
    (
        "application-elastic.yaml",
        include_bytes!("../../packaged/application-elastic.yaml"),
    ),
];

/// The class-path directory after the packaged files: the image's `loader.path` entry.
const EXTRA_CLASSES: &str = "/app/extra-classes/";

/// A packaged file by its class-path name.
#[must_use]
pub fn packaged(name: &str) -> Option<&'static [u8]> {
    PACKAGED.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// The file system as config data sees it.
#[derive(Clone, Debug)]
pub struct FileSystem {
    test_root: Option<PathBuf>,
    /// The working directory, where relative paths are read.
    cwd: PathBuf,
    /// `user.dir`, as if the root were `/`.
    user_dir: String,
}

impl FileSystem {
    /// The process's file system: absolute paths beneath `test_root` when given (the test
    /// seam of design.md section 11), relative paths against the working directory.
    #[must_use]
    pub fn new(test_root: Option<PathBuf>) -> Self {
        Self::at(test_root, std::env::current_dir().unwrap_or_default())
    }

    /// The file system seen from the working directory `cwd`.
    #[must_use]
    pub fn at(test_root: Option<PathBuf>, cwd: PathBuf) -> Self {
        let logical = test_root
            .as_ref()
            .and_then(|root| cwd.strip_prefix(root).ok())
            .map(|rel| format!("/{}", rel.to_string_lossy()));
        let user_dir = java_file(&logical.unwrap_or_else(|| cwd.to_string_lossy().into_owned()));
        Self {
            test_root,
            cwd,
            user_dir,
        }
    }

    /// The path to read for a Java `File` path.
    #[must_use]
    pub fn physical(&self, file: &str) -> PathBuf {
        match (&self.test_root, file.strip_prefix('/')) {
            (Some(root), Some(rest)) => root.join(rest),
            (None, Some(_)) => PathBuf::from(file),
            (_, None) => self.cwd.join(file),
        }
    }

    /// `File.getAbsolutePath()`.
    #[must_use]
    pub fn absolute(&self, file: &str) -> String {
        if file.starts_with('/') {
            file.to_owned()
        } else if file.is_empty() {
            self.user_dir.clone()
        } else if self.user_dir == "/" {
            format!("/{file}")
        } else {
            format!("{}/{file}", self.user_dir)
        }
    }

    fn exists(&self, file: &str) -> bool {
        self.physical(file).exists()
    }

    fn is_dir(&self, file: &str) -> bool {
        self.physical(file).is_dir()
    }
}

/// `new File(path).getPath()` on Unix: duplicate slashes collapsed, a trailing slash
/// removed.
#[must_use]
pub fn java_file(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        if c == '/' && out.ends_with('/') {
            continue;
        }
        out.push(c);
    }
    if out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// `new File(parent, child).getPath()`.
fn java_child(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        java_file(child)
    } else {
        java_file(&format!("{parent}/{child}"))
    }
}

/// What a `classpath:` name resolves to.
enum ClassPathHit {
    /// A packaged file, inside the war.
    Packaged(&'static [u8]),
    /// The root of `WEB-INF/classes`, inside the war.
    PackagedRoot,
    /// A file or directory beneath `/app/extra-classes/`, by its `File` path.
    Extra(String),
}

/// A resource config data reads.
#[derive(Clone, Debug)]
pub enum Resource {
    /// `ClassPathResource`, by its path (cleaned, no leading `/`).
    ClassPath(String),
    /// `FileUrlResource`: the URL as it prints, and the `File` it stands for.
    FileUrl {
        /// `URL.toString()`.
        url: String,
        /// The `File` path.
        file: String,
    },
    /// `FileSystemResource`, from a wildcard listing: the `File` path.
    FileSystem(String),
    /// `UrlResource` with a protocol other than `file:`.
    Url(String),
}

/// A resource's identity: `StandardConfigDataResource.equals` compares the underlying
/// absolute file where there is one, else the resource.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ResourceKey {
    /// An absolute file path.
    File(String),
    /// A class-path resource with no file (packaged or missing).
    ClassPath(String),
    /// A URL.
    Url(String),
}

impl Resource {
    fn class_path_hit(path: &str, fs: &FileSystem) -> Option<ClassPathHit> {
        if path.split('/').any(|e| e == "..") {
            return None;
        }
        if let Some(bytes) = packaged(path) {
            return Some(ClassPathHit::Packaged(bytes));
        }
        if path.is_empty() {
            return Some(ClassPathHit::PackagedRoot);
        }
        let file = java_file(&format!("{EXTRA_CLASSES}{path}"));
        fs.exists(&file).then_some(ClassPathHit::Extra(file))
    }

    /// `getDescription()`, which origins print (config.error.005).
    #[must_use]
    pub fn description(&self, fs: &FileSystem) -> String {
        match self {
            Self::ClassPath(path) => format!("class path resource [{path}]"),
            Self::FileUrl { url, .. } | Self::Url(url) => format!("URL [{url}]"),
            Self::FileSystem(file) => format!("file [{}]", fs.absolute(file)),
        }
    }

    /// `StandardConfigDataResource.toString()`: `file [<path>]` for a file, else the
    /// description.
    #[must_use]
    pub fn to_config_string(&self, fs: &FileSystem) -> String {
        match self {
            Self::FileUrl { file, .. } | Self::FileSystem(file) => format!("file [{file}]"),
            _ => self.description(fs),
        }
    }

    /// `getFilename()`.
    #[must_use]
    pub fn filename(&self) -> String {
        match self {
            Self::ClassPath(path) => path.rsplit('/').next().unwrap_or_default().to_owned(),
            Self::FileUrl { file, .. } | Self::FileSystem(file) => {
                file.rsplit('/').next().unwrap_or_default().to_owned()
            }
            Self::Url(url) => url.rsplit('/').next().unwrap_or_default().to_owned(),
        }
    }

    /// `exists()`. A URL resource is taken to exist, so that loading it fails loudly.
    #[must_use]
    pub fn exists(&self, fs: &FileSystem) -> bool {
        match self {
            Self::ClassPath(path) => Self::class_path_hit(path, fs).is_some(),
            Self::FileUrl { file, .. } | Self::FileSystem(file) => fs.exists(file),
            Self::Url(_) => true,
        }
    }

    /// `getFile()`, where the resource is a file in the file system.
    fn file(&self, fs: &FileSystem) -> Option<String> {
        match self {
            Self::ClassPath(path) => match Self::class_path_hit(path, fs) {
                Some(ClassPathHit::Extra(file)) => Some(file),
                _ => None,
            },
            Self::FileUrl { file, .. } | Self::FileSystem(file) => Some(file.clone()),
            Self::Url(_) => None,
        }
    }

    /// The identity `StandardConfigDataResource.equals` uses.
    #[must_use]
    pub fn key(&self, fs: &FileSystem) -> ResourceKey {
        match self.file(fs) {
            Some(file) => ResourceKey::File(fs.absolute(&file)),
            None => match self {
                Self::Url(url) => ResourceKey::Url(clean_path(url)),
                Self::ClassPath(path) => ResourceKey::ClassPath(path.clone()),
                Self::FileUrl { file, .. } | Self::FileSystem(file) => {
                    ResourceKey::File(fs.absolute(file))
                }
            },
        }
    }

    /// The resource's bytes.
    ///
    /// # Errors
    ///
    /// The run-failed exception for a resource that cannot be read: a URL resource, or an
    /// I/O error.
    pub fn read(&self, fs: &FileSystem) -> Result<Vec<u8>, JavaException> {
        let read_file = |file: &str| {
            std::fs::read(fs.physical(file)).map_err(|e| {
                let reason = if fs.is_dir(file) {
                    "Is a directory".to_owned()
                } else {
                    io_reason(&e)
                };
                JavaException::new(
                    "java.io.FileNotFoundException",
                    format!("{file} ({reason})"),
                )
            })
        };
        match self {
            Self::ClassPath(path) => match Self::class_path_hit(path, fs) {
                Some(ClassPathHit::Packaged(bytes)) => Ok(bytes.to_vec()),
                Some(ClassPathHit::Extra(file)) => read_file(&file),
                Some(ClassPathHit::PackagedRoot) | None => Err(JavaException::new(
                    "java.io.FileNotFoundException",
                    format!(
                        "{} cannot be opened because it does not exist",
                        self.description(fs)
                    ),
                )),
            },
            Self::FileUrl { file, .. } | Self::FileSystem(file) => read_file(file),
            Self::Url(url) => Err(JavaException::new(
                "java.lang.IllegalStateException",
                format!(
                    "Config data resource 'URL [{url}]' is not supported: Frevo reads file: \
                     and classpath: resources only"
                ),
            )),
        }
    }
}

/// The JDK's reason text for an I/O error, as `FileNotFoundException` prints it.
fn io_reason(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".to_owned(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_owned(),
        _ => e.to_string(),
    }
}

/// The URL protocols the image's JVM has handlers for: the JDK's, and the `nested:` and
/// `jar:` handlers Spring Boot's launcher registers.
const KNOWN_PROTOCOLS: [&str; 8] = [
    "file", "jar", "http", "https", "ftp", "mailto", "jrt", "nested",
];

/// The `scheme:` of a URL, if the text starts with one (`URI` scheme syntax).
fn scheme(location: &str) -> Option<&str> {
    let colon = location.find(':')?;
    let scheme = &location[..colon];
    let mut chars = scheme.chars();
    let first = chars.next()?;
    (first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
    .then_some(scheme)
}

/// `ResourceUtils.isUrl(location)`.
fn is_url(location: &str) -> bool {
    location.starts_with("classpath:")
        || scheme(location)
            .is_some_and(|s| KNOWN_PROTOCOLS.contains(&s.to_ascii_lowercase().as_str()))
}

/// Whether `java.net.URI` accepts the text (after `toURI`'s spaces-to-`%20`).
fn is_uri(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut fragment = false;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'%' => {
                let hex = |j: usize| bytes.get(j).is_some_and(u8::is_ascii_hexdigit);
                if !(hex(i + 1) && hex(i + 2)) {
                    return false;
                }
                i += 2;
            }
            b'#' if !fragment => fragment = true,
            b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}' | b'[' | b']' | b'#' => {
                return false;
            }
            c if c < 0x20 || c == 0x7F => return false,
            _ => {}
        }
        i += 1;
    }
    true
}

/// URI decoding of `%XX` escapes, as UTF-8.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            if let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A `file:` URL's resource: `new FileUrlResource(ResourceUtils.toURL(location))`.
fn file_url(location: &str) -> Resource {
    let rest = &location[location.find(':').map_or(0, |i| i + 1)..];
    let spaced = rest.replace(' ', "%20");
    let valid = is_uri(&spaced);
    let text = if valid { spaced.as_str() } else { rest };
    let (authority, path) = match text.strip_prefix("//") {
        Some(after) => {
            let end = after.find('/').unwrap_or(after.len());
            (&after[..end], &after[end..])
        }
        None => ("", text),
    };
    let url = if authority.is_empty() {
        format!("file:{path}")
    } else {
        format!("file://{authority}{path}")
    };
    // `getFile()`: the URI's scheme-specific part (no fragment), decoded.
    let without_fragment = path.split('#').next().unwrap_or_default();
    let decoded = if valid {
        percent_decode(without_fragment)
    } else {
        without_fragment.to_owned()
    };
    let file = if authority.is_empty() {
        java_file(&decoded)
    } else {
        java_file(&format!("//{authority}{decoded}"))
    };
    Resource::FileUrl { url, file }
}

/// The failure of a Spring `Assert.state`.
fn illegal_state(message: String) -> ConfigDataFailure {
    ConfigDataFailure::RunFailed(JavaException::new(
        "java.lang.IllegalStateException",
        message,
    ))
}

/// `LocationResourceLoader.isPattern`.
#[must_use]
pub fn is_pattern(location: &str) -> bool {
    location.contains('*')
}

/// `LocationResourceLoader.getResource(location)`.
///
/// # Errors
///
/// When the location is a pattern.
pub fn get_resource(location: &str) -> Result<Resource, ConfigDataFailure> {
    if is_pattern(location) {
        return Err(illegal_state(format!(
            "Location '{location}' must not be a pattern"
        )));
    }
    let mut location = clean_path(location);
    if !is_url(&location) {
        location = format!("file:{location}");
    }
    if let Some(path) = location.strip_prefix("classpath:") {
        let path = clean_path(path);
        return Ok(Resource::ClassPath(
            path.strip_prefix('/').unwrap_or(&path).to_owned(),
        ));
    }
    let protocol = scheme(&location).unwrap_or_default().to_ascii_lowercase();
    Ok(if protocol == "file" {
        file_url(&location)
    } else {
        Resource::Url(location)
    })
}

/// What a wildcard location lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceType {
    /// Files named as the location's last element, in each subdirectory.
    File,
    /// The subdirectories themselves.
    Directory,
}

/// `LocationResourceLoader.getResources(location, type)`: one `*/` expanded to the
/// visible subdirectories, in absolute-path order (config.source.004, .029).
///
/// # Errors
///
/// When the pattern is not one `*/` (config.source.029), or its directory is not in the
/// file system.
pub fn get_resources(
    location: &str,
    kind: ResourceType,
    fs: &FileSystem,
) -> Result<Vec<Resource>, ConfigDataFailure> {
    if location.starts_with("classpath*:") {
        return Err(illegal_state(format!(
            "Location '{location}' cannot use classpath wildcards"
        )));
    }
    if location.matches('*').count() != 1 {
        return Err(illegal_state(format!(
            "Location '{location}' cannot contain multiple wildcards"
        )));
    }
    let directory_path = match kind {
        ResourceType::Directory => location,
        ResourceType::File => &location[..location.rfind('/').map_or(0, |i| i + 1)],
    };
    if !directory_path.ends_with("*/") {
        return Err(illegal_state(format!(
            "Location '{location}' must end with '*/'"
        )));
    }
    let directory = &location[..location.find("*/").unwrap_or(0)];
    let file_name = &location[location.rfind('/').map_or(0, |i| i + 1)..];
    let resource = get_resource(directory)?;
    if !resource.exists(fs) {
        return Ok(Vec::new());
    }
    let Some(file) = resource.file(fs) else {
        return Err(ConfigDataFailure::RunFailed(
            JavaException::new(
                "java.lang.IllegalStateException",
                format!("Unable to load config data resource from pattern '{location}'"),
            )
            .caused_by(JavaException::new(
                "java.io.FileNotFoundException",
                format!(
                    "{} cannot be resolved to absolute file path because it does not reside \
                     in the file system",
                    resource.description(fs)
                ),
            )),
        ));
    };
    if !fs.is_dir(&file) {
        return Ok(Vec::new());
    }
    let mut subdirectories: Vec<String> = list(fs, &file)
        .into_iter()
        .filter(|(name, path)| !name.starts_with("..") && path.is_dir())
        .map(|(name, _)| java_child(&file, &name))
        .collect();
    subdirectories.sort_by(|a, b| {
        fs.absolute(a)
            .encode_utf16()
            .cmp(fs.absolute(b).encode_utf16())
    });
    Ok(match kind {
        ResourceType::Directory => subdirectories
            .into_iter()
            .map(Resource::FileSystem)
            .collect(),
        ResourceType::File => subdirectories
            .iter()
            .flat_map(|dir| {
                let mut files: Vec<String> = list(fs, dir)
                    .into_iter()
                    .filter(|(name, _)| name == file_name)
                    .map(|(name, _)| java_child(dir, &name))
                    .collect();
                files.sort();
                files
            })
            .map(Resource::FileSystem)
            .collect(),
    })
}

/// The entries of a directory: name and physical path.
fn list(fs: &FileSystem, dir: &str) -> Vec<(String, PathBuf)> {
    std::fs::read_dir(fs.physical(dir))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
                .collect()
        })
        .unwrap_or_default()
}

/// `StandardConfigDataLocationResolver.URL_PREFIX` (`^([a-zA-Z][a-zA-Z0-9*]*?:)(.*$)`)
/// matches the whole text.
#[must_use]
pub fn has_url_prefix(location: &str) -> bool {
    let mut chars = location.char_indices();
    if !chars.next().is_some_and(|(_, c)| c.is_ascii_alphabetic()) {
        return false;
    }
    for (i, c) in chars {
        if c == ':' {
            return !location[i + 1..].chars().any(is_line_terminator);
        }
        if !(c.is_ascii_alphanumeric() || c == '*') {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_by_location() {
        // covers: config.source.008, config.source.016, config.source.018
        let fs = FileSystem::new(None);
        let r = get_resource("file:./nope.yaml").unwrap();
        assert_eq!(r.to_config_string(&fs), "file [nope.yaml]");
        assert_eq!(r.description(&fs), "URL [file:nope.yaml]");
        let r = get_resource("file:./config/missing.yaml").unwrap();
        assert_eq!(r.to_config_string(&fs), "file [config/missing.yaml]");
        let r = get_resource("file:///configs/another.application.yaml").unwrap();
        assert_eq!(
            r.to_config_string(&fs),
            "file [/configs/another.application.yaml]"
        );
        assert_eq!(
            r.description(&fs),
            "URL [file:/configs/another.application.yaml]"
        );
        let r = get_resource("/app/config/application-extra.yaml").unwrap();
        assert_eq!(
            r.description(&fs),
            "URL [file:/app/config/application-extra.yaml]"
        );
        let r = get_resource("conf/my file.yaml").unwrap();
        assert_eq!(r.description(&fs), "URL [file:conf/my%20file.yaml]");
        assert_eq!(r.to_config_string(&fs), "file [conf/my file.yaml]");
        // an unknown protocol is a relative file name
        let r = get_resource("foo:bar.yaml").unwrap();
        assert_eq!(r.to_config_string(&fs), "file [foo:bar.yaml]");
        assert!(matches!(
            get_resource("https://example.org/a.yaml").unwrap(),
            Resource::Url(_)
        ));
    }

    #[test]
    fn class_path_resources_are_packaged_then_extra_classes() {
        // covers: config.source.001, config.source.017
        let fs = FileSystem::new(None);
        let r = get_resource("classpath:/application-cds.yaml").unwrap();
        assert_eq!(
            r.to_config_string(&fs),
            "class path resource [application-cds.yaml]"
        );
        assert!(r.exists(&fs));
        assert_eq!(
            r.read(&fs).unwrap(),
            include_bytes!("../../packaged/application-cds.yaml")
        );
        let r = get_resource("classpath:/another.application.yaml").unwrap();
        assert_eq!(
            r.description(&fs),
            "class path resource [another.application.yaml]"
        );
        let app = std::str::from_utf8(packaged("application.yaml").unwrap()).unwrap();
        assert!(app.contains("    name: \"hapi-fhir-jpaserver-starter\"\n"));
    }

    #[test]
    fn url_prefixes() {
        assert!(has_url_prefix("configserver:"));
        assert!(has_url_prefix("file:./x"));
        assert!(has_url_prefix("a*b:x"));
        assert!(!has_url_prefix("conf/x.yaml"));
        assert!(!has_url_prefix("/abs:x"));
        assert!(!has_url_prefix("x-y:z"));
        assert!(!has_url_prefix("c:\nx"));
    }

    #[test]
    fn java_file_paths() {
        assert_eq!(java_file("conf/"), "conf");
        assert_eq!(java_file("//host/x"), "/host/x");
        assert_eq!(java_file("/"), "/");
        assert_eq!(java_child("conf", "a"), "conf/a");
        assert_eq!(percent_decode("a%20b%zz"), "a b%zz");
    }
}
