use std::path::PathBuf;

pub fn engine_data_dir() -> Result<PathBuf, String> {
    let root = {
        #[cfg(target_os = "android")]
        {
            android_data_dir()?
        }

        #[cfg(not(target_os = "android"))]
        {
            std::env::current_dir()
                .map_err(|error| format!("No se pudo obtener la carpeta del proyecto: {error}"))?
        }
    };

    let directories = [
        "Assets",
        "Mods-PE",
        "Mods-VSlice",
        "Mods-Snowy",
        "Settings",
        "Saves",
        "Cache",
        "Logs",
        "config/mods",
    ];

    for directory in directories {
        std::fs::create_dir_all(root.join(directory))
            .map_err(|error| format!("No se pudo crear {directory}: {error}"))?;
    }

    #[cfg(target_os = "android")]
    ensure_android_config(&root)?;

    #[cfg(not(target_os = "android"))]
    seed_default_files(&root)?;

    Ok(root)
}

#[cfg(not(target_os = "android"))]
fn seed_default_files(root: &PathBuf) -> Result<(), String> {
    let files: [(&str, &[u8]); 4] = [
        (
            "config/mods/active.json",
            include_bytes!("../../config/mods/active.json"),
        ),
        (
            "Mods-PE/test-mod/pack.json",
            include_bytes!("../../Mods-PE/test-mod/pack.json"),
        ),
        (
            "Mods-PE/test-mod/characters/hero.json",
            include_bytes!("../../Mods-PE/test-mod/characters/hero.json"),
        ),
        (
            "Mods-PE/test-mod/characters/hero.png",
            include_bytes!("../../Mods-PE/test-mod/characters/hero.png"),
        ),
    ];

    for (relative_path, contents) in files {
        let destination = root.join(relative_path);

        if destination.exists() {
            continue;
        }

        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("No se pudo crear la carpeta: {error}"))?;
        }

        std::fs::write(&destination, contents)
            .map_err(|error| format!("No se pudo copiar {relative_path}: {error}"))?;

        println!("Archivo inicial instalado: {relative_path}");
    }

    Ok(())
}

#[cfg(target_os = "android")]
fn ensure_android_config(root: &PathBuf) -> Result<(), String> {
    let active_file = root.join("config/mods/active.json");

    if !active_file.exists() {
        std::fs::write(&active_file, "[]")
            .map_err(|error| format!("No se pudo crear active.json: {error}"))?;
    }

    Ok(())
}

#[cfg(target_os = "android")]
fn android_data_dir() -> Result<PathBuf, String> {
    use miniquad::native::android;
    use std::ffi::CString;

    unsafe {
        let env = android::attach_jni_env();

        if env.is_null() {
            return Err("No se pudo obtener el entorno JNI".into());
        }

        let activity = android::ACTIVITY;

        if activity.is_null() {
            return Err("La actividad Android no está disponible".into());
        }

        // Consultar la versión de Android.
        let find_class = (**env).FindClass.ok_or("Falta JNI FindClass")?;

        let version_class = find_class(
            env,
            CString::new("android/os/Build$VERSION").unwrap().as_ptr(),
        );

        if version_class.is_null() {
            return Err("No se pudo consultar la versión de Android".into());
        }

        let get_static_field = (**env)
            .GetStaticFieldID
            .ok_or("Falta JNI GetStaticFieldID")?;

        let sdk_field = get_static_field(
            env,
            version_class,
            CString::new("SDK_INT").unwrap().as_ptr(),
            CString::new("I").unwrap().as_ptr(),
        );

        if sdk_field.is_null() {
            return Err("No se encontró la versión de Android".into());
        }

        let sdk_version =
            (**env)
                .GetStaticIntField
                .ok_or("Falta JNI GetStaticIntField")?(env, version_class, sdk_field);

        if sdk_version < 30 {
            return Err(
                "El acceso automático al almacenamiento compartido requiere Android 11 o posterior."
                    .into(),
            );
        }

        // Comprobar MANAGE_EXTERNAL_STORAGE.
        let environment_class = find_class(
            env,
            CString::new("android/os/Environment").unwrap().as_ptr(),
        );

        if environment_class.is_null() {
            return Err("No se encontró Android Environment".into());
        }

        let get_permission = (**env)
            .GetStaticMethodID
            .ok_or("Falta JNI GetStaticMethodID")?(
            env,
            environment_class,
            CString::new("isExternalStorageManager").unwrap().as_ptr(),
            CString::new("()Z").unwrap().as_ptr(),
        );

        if get_permission.is_null() {
            return Err("No se encontró isExternalStorageManager()".into());
        }

        let has_permission = (**env)
            .CallStaticBooleanMethod
            .ok_or("Falta JNI CallStaticBooleanMethod")?(
            env, environment_class, get_permission
        ) != 0;

        if !has_permission {
            // Abrir los ajustes de acceso a todos los archivos.
            let action = (**env).NewStringUTF.ok_or("Falta JNI NewStringUTF")?(
                env,
                CString::new("android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION")
                    .unwrap()
                    .as_ptr(),
            );

            if action.is_null() {
                return Err("No se pudo crear la acción de Android".into());
            }

            let intent = android::ndk_utils::new_object!(
                env,
                "android/content/Intent",
                "(Ljava/lang/String;)V",
                action
            );

            if intent.is_null() {
                return Err("No se pudo crear el Intent de permisos".into());
            }

            android::ndk_utils::call_void_method!(
                env,
                activity,
                "startActivity",
                "(Landroid/content/Intent;)V",
                intent
            );

            return Err(
                "Concede a Snowy Engine el permiso «Permitir administrar todos los archivos» y vuelve a abrir la aplicación."
                    .into(),
            );
        }

        println!("Permiso de almacenamiento: concedido");

        Ok(PathBuf::from("/storage/emulated/0/SnowyEngine"))
    }
}
