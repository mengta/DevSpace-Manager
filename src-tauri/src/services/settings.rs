use crate::domain::models::DiskStrategy;
use crate::error::AppResult;

pub async fn get(strategy: &DiskStrategy) -> DiskStrategy {
    strategy.clone()
}

pub async fn update(strategy: &DiskStrategy) -> AppResult<()> {
    crate::infra::store::json::save(strategy).await
}

pub async fn protected_paths_add(strategy: &mut DiskStrategy, path: String) -> AppResult<Vec<String>> {
    if !strategy.protected_paths.contains(&path) {
        strategy.protected_paths.push(path);
    }
    crate::infra::store::json::save(strategy).await?;
    Ok(strategy.protected_paths.clone())
}

pub async fn protected_paths_remove(strategy: &mut DiskStrategy, path: String) -> AppResult<Vec<String>> {
    strategy.protected_paths.retain(|p| p != &path);
    crate::infra::store::json::save(strategy).await?;
    Ok(strategy.protected_paths.clone())
}

pub fn protected_paths_list(strategy: &DiskStrategy) -> Vec<String> {
    strategy.protected_paths.clone()
}