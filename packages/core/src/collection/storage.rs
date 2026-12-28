use crate::collection::Collection;
use crate::error::{Error, Result};
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};
use tokio::fs;

/// Serialised on-disk representation of a collection
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CollectionFile {
    version: u32,
    collection: Collection,
}

/// YAML mapping value that keeps the last entry for a repeated key.
///
/// Collections saved before the request item stopped duplicating `id` and
/// `name` contain both keys twice per request (the item's copy and the
/// flattened request's copy). `serde_yaml` refuses to build a `Value` from
/// such a file, so it is read through this wrapper, which resolves duplicates
/// the same way JSON consumers did (last key wins, i.e. the request's own).
struct LenientYaml(serde_yaml::Value);

impl<'de> Deserialize<'de> for LenientYaml {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct LenientVisitor;

        impl<'de> Visitor<'de> for LenientVisitor {
            type Value = LenientYaml;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("any YAML value")
            }

            fn visit_bool<E>(self, value: bool) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::Bool(value)))
            }

            fn visit_i64<E>(self, value: i64) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::Number(value.into())))
            }

            fn visit_u64<E>(self, value: u64) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::Number(value.into())))
            }

            fn visit_f64<E>(self, value: f64) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::Number(value.into())))
            }

            fn visit_str<E>(self, value: &str) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::String(value.to_owned())))
            }

            fn visit_string<E>(self, value: String) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::String(value)))
            }

            fn visit_unit<E>(self) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::Null))
            }

            fn visit_none<E>(self) -> std::result::Result<Self::Value, E> {
                Ok(LenientYaml(serde_yaml::Value::Null))
            }

            fn visit_some<D>(self, deserializer: D) -> std::result::Result<Self::Value, D::Error>
            where
                D: Deserializer<'de>,
            {
                LenientYaml::deserialize(deserializer)
            }

            fn visit_seq<A>(self, mut seq: A) -> std::result::Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut values = Vec::new();
                while let Some(value) = seq.next_element::<LenientYaml>()? {
                    values.push(value.0);
                }
                Ok(LenientYaml(serde_yaml::Value::Sequence(values)))
            }

            fn visit_map<A>(self, mut map: A) -> std::result::Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut mapping = serde_yaml::Mapping::new();
                while let Some(key) = map.next_key::<LenientYaml>()? {
                    let value = map.next_value::<LenientYaml>()?;
                    // `Mapping::insert` replaces an existing key; last wins.
                    mapping.insert(key.0, value.0);
                }
                Ok(LenientYaml(serde_yaml::Value::Mapping(mapping)))
            }
        }

        deserializer.deserialize_any(LenientVisitor)
    }
}

/// Parse a collection file, falling back to a duplicate-key-tolerant read for
/// files written before request items stopped repeating `id` and `name`.
fn parse_collection_file(content: &str) -> Result<CollectionFile> {
    match serde_yaml::from_str(content) {
        Ok(file) => Ok(file),
        Err(strict_error) => {
            let lenient =
                match LenientYaml::deserialize(serde_yaml::Deserializer::from_str(content)) {
                    Ok(value) => value,
                    Err(_) => return Err(Error::Yaml(strict_error)),
                };
            serde_yaml::from_value(lenient.0).map_err(|_| Error::Yaml(strict_error))
        }
    }
}

/// File-based collection storage using YAML
///
/// Collections are stored as `collection.yaml` files inside a workspace
/// directory. Layout:
/// ```text
/// workspace/
/// ├── collections/
/// │   ├── <id>/
/// │   │   └── collection.yaml
/// ```
pub struct CollectionStorage {
    workspace_root: PathBuf,
}

impl CollectionStorage {
    /// Create storage rooted at the given workspace directory
    pub fn new(workspace_root: impl Into<PathBuf>) -> Self {
        Self {
            workspace_root: workspace_root.into(),
        }
    }

    /// Resolve the directory for a collection id
    fn collection_dir(&self, id: &str) -> PathBuf {
        self.workspace_root.join("collections").join(id)
    }

    /// Resolve the YAML file for a collection id
    fn collection_file(&self, id: &str) -> PathBuf {
        self.collection_dir(id).join("collection.yaml")
    }

    /// Save a collection to disk as YAML
    pub async fn save(&self, collection: &Collection) -> Result<()> {
        let dir = self.collection_dir(&collection.id);
        fs::create_dir_all(&dir).await?;

        let file = CollectionFile {
            version: 1,
            collection: collection.clone(),
        };

        let yaml = serde_yaml::to_string(&file)?;
        let path = self.collection_file(&collection.id);
        // Atomic write: write to .tmp then rename for crash safety
        let tmp_path = path.with_extension("yaml.tmp");
        fs::write(&tmp_path, yaml).await?;
        fs::rename(&tmp_path, &path).await?;

        Ok(())
    }

    /// Load a single collection by id from disk
    pub async fn load(&self, id: &str) -> Result<Collection> {
        let path = self.collection_file(id);
        if !path.exists() {
            return Err(Error::storage(format!("Collection not found: {}", id)));
        }

        let content = fs::read_to_string(&path).await?;
        let file = parse_collection_file(&content)?;
        Ok(file.collection)
    }

    /// Delete a collection directory from disk
    pub async fn delete(&self, id: &str) -> Result<()> {
        let dir = self.collection_dir(id);
        if dir.exists() {
            fs::remove_dir_all(&dir).await?;
        }
        Ok(())
    }

    /// List all collection ids in the workspace
    pub async fn list_ids(&self) -> Result<Vec<String>> {
        let collections_dir = self.workspace_root.join("collections");
        if !collections_dir.exists() {
            return Ok(Vec::new());
        }

        let mut ids = Vec::new();
        let mut entries = fs::read_dir(&collections_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            if entry.file_type().await?.is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    ids.push(name.to_string());
                }
            }
        }
        Ok(ids)
    }

    /// Load all collections in the workspace
    pub async fn list_all(&self) -> Result<Vec<Collection>> {
        let ids = self.list_ids().await?;
        let mut collections = Vec::with_capacity(ids.len());
        for id in ids {
            match self.load(&id).await {
                Ok(c) => collections.push(c),
                Err(e) => {
                    // Log but don't fail; skip corrupt collections
                    eprintln!("Failed to load collection {}: {}", id, e);
                }
            }
        }
        Ok(collections)
    }

    /// Get the workspace root path
    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collection::CollectionItem;

    #[tokio::test]
    async fn test_save_and_load_collection() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = CollectionStorage::new(tmp.path());

        let collection = Collection::new("Test API");
        storage.save(&collection).await.unwrap();

        let loaded = storage.load(&collection.id).await.unwrap();
        assert_eq!(loaded.name, "Test API");
        assert_eq!(loaded.id, collection.id);
    }

    #[tokio::test]
    async fn test_delete_collection() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = CollectionStorage::new(tmp.path());

        let collection = Collection::new("Test");
        storage.save(&collection).await.unwrap();
        storage.delete(&collection.id).await.unwrap();

        let result = storage.load(&collection.id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_list_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = CollectionStorage::new(tmp.path());

        storage.save(&Collection::new("A")).await.unwrap();
        storage.save(&Collection::new("B")).await.unwrap();

        let mut ids = storage.list_ids().await.unwrap();
        ids.sort();
        assert_eq!(ids.len(), 2);
    }

    #[tokio::test]
    async fn test_load_collection_saved_with_duplicate_request_id_and_name() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = CollectionStorage::new(tmp.path());
        // Fixture is a real file written by ReqForge 0.2.1 before the request
        // item stopped repeating the request's id and name.
        let legacy = "\
version: 1
collection:
  id: legacy-id
  name: Legacy
  description: null
  auth: null
  headers: []
  variables: []
  items:
  - type: folder
    id: folder-id
    name: Posts
    description: null
    children:
    - type: request
      id: item-id
      name: Get post
      id: 00000000-0000-0000-0000-000000000002
      name: Get post
      method: GET
      url: '{{baseUrl}}/posts'
      headers: []
      params: []
      body:
        contentType: null
        content: ''
        mode: none
      auth: null
      settings:
        timeout_ms: null
        follow_redirects: true
        max_redirects: 10
        verify_ssl: true
        proxy_url: null
        retry_count: 0
        retry_delay_ms: 0
      pre_request_script: null
      post_response_script: null
      test_script: null
      description: null
    auth: null
  created_at: 2026-07-13T00:00:00Z
  updated_at: 2026-07-13T00:00:00Z
";
        let dir = tmp.path().join("collections").join("legacy-id");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("collection.yaml"), legacy).unwrap();

        let loaded = storage.load("legacy-id").await.unwrap();
        assert_eq!(loaded.name, "Legacy");
        assert_eq!(loaded.request_count(), 1);

        let CollectionItem::Folder { children, .. } = &loaded.items[0] else {
            panic!("Expected folder");
        };
        let CollectionItem::Request { request } = &children[0] else {
            panic!("Expected request");
        };
        assert_eq!(request.id, "00000000-0000-0000-0000-000000000002");
        assert_eq!(request.name, "Get post");
        assert_eq!(request.url, "{{baseUrl}}/posts");

        // Saving again writes the deduplicated shape, which strict YAML can
        // then read back without the tolerant path.
        storage.save(&loaded).await.unwrap();
        let rewritten = std::fs::read_to_string(dir.join("collection.yaml")).unwrap();
        assert_eq!(rewritten.matches("  id: 00000000").count(), 1);
        assert_eq!(rewritten.matches("  name: Get post").count(), 1);
        let reparsed: CollectionFile = serde_yaml::from_str(&rewritten).unwrap();
        assert_eq!(reparsed.collection.name, "Legacy");
    }

    #[tokio::test]
    async fn test_load_still_rejects_malformed_collection() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = CollectionStorage::new(tmp.path());
        let dir = tmp.path().join("collections").join("broken");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("collection.yaml"), "version: 1\ncollection: [").unwrap();

        assert!(storage.load("broken").await.is_err());
    }
}
