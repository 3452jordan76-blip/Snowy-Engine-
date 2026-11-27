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

    seed_default_files(&root)?;

    Ok(root)
}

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
fn android_data_dir() -> Result<PathBuf, String> {
    use std::ffi::{CStr, CString};
    use std::ptr;

    unsafe {
        use miniquad::native::android;

        let env = android::attach_jni_env();

        if env.is_null() {
            return Err("No se pudo obtener el entorno JNI".into());
        }

        let activity = android::ACTIVITY;

        if activity.is_null() {
            return Err("La actividad Android todavía no está disponible".into());
        }

        let activity_class =
            (**env).GetObjectClass.ok_or("Falta JNI GetObjectClass")?(env, activity);

        if activity_class.is_null() {
            return Err("No se pudo consultar la actividad Android".into());
        }

        let get_files_dir_name = CString::new("getFilesDir").unwrap();
        let file_signature = CString::new("()Ljava/io/File;").unwrap();

        let get_files_dir = (**env).GetMethodID.ok_or("Falta JNI GetMethodID")?(
            env,
            activity_class,
            get_files_dir_name.as_ptr(),
            file_signature.as_ptr(),
        );

        if get_files_dir.is_null() {
            return Err("No se encontró getFilesDir()".into());
        }

        let files_dir =
            (**env)
                .CallObjectMethod
                .ok_or("Falta JNI CallObjectMethod")?(env, activity, get_files_dir);

        if files_dir.is_null() {
            return Err("Android no devolvió la carpeta privada".into());
        }

        let file_class = (**env).GetObjectClass.ok_or("Falta JNI GetObjectClass")?(env, files_dir);

        if file_class.is_null() {
            return Err("No se pudo consultar el objeto File".into());
        }

        let get_absolute_path_name = CString::new("getAbsolutePath").unwrap();
        let string_signature = CString::new("()Ljava/lang/String;").unwrap();

        let get_absolute_path = (**env).GetMethodID.ok_or("Falta JNI GetMethodID")?(
            env,
            file_class,
            get_absolute_path_name.as_ptr(),
            string_signature.as_ptr(),
        );

        if get_absolute_path.is_null() {
            return Err("No se encontró getAbsolutePath()".into());
        }

        let path_string = (**env)
            .CallObjectMethod
            .ok_or("Falta JNI CallObjectMethod")?(
            env, files_dir, get_absolute_path
        ) as miniquad::native::android::ndk_sys::jstring;

        if path_string.is_null() {
            return Err("Android no devolvió la ruta privada".into());
        }

        let chars = (**env)
            .GetStringUTFChars
            .ok_or("Falta JNI GetStringUTFChars")?(
            env, path_string, ptr::null_mut()
        );

        if chars.is_null() {
            return Err("No se pudo convertir la ruta Android".into());
        }

        let path = CStr::from_ptr(chars).to_string_lossy().into_owned();

        (**env)
            .ReleaseStringUTFChars
            .ok_or("Falta JNI ReleaseStringUTFChars")?(env, path_string, chars);

        if path.is_empty() {
            return Err("La ruta privada de Android está vacía".into());
        }

        Ok(PathBuf::from(path))
    }
}
