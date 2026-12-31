#![cfg(all(
    feature = "gpu",
    any(target_os = "linux", target_os = "android", windows)
))]

#[test]
fn names_only_gpus_have_no_usage_or_memory() {
    let Ok(gpus) = sinf::gpu::Gpus::new_with_refreshed_names() else {
        return;
    };
    for gpu in &gpus {
        assert!(gpu.usage().is_none());
        assert!(gpu.total_memory().is_none());
        assert!(gpu.used_memory().is_none());
    }
}

#[test]
fn no_vulkan_gpus_keep_names() {
    let Ok(mut gpus) = sinf::gpu::Gpus::new_with_refreshed_list_without_vulkan() else {
        return;
    };
    let len = gpus.len();
    for gpu in &gpus {
        assert!(gpu.vendor().is_some());
    }
    gpus.refresh(true);
    assert_eq!(gpus.len(), len);
    assert!(gpus.iter().all(|gpu| gpu.vendor().is_some()));
}
