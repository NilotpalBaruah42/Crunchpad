use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=resources/app.manifest");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico_path = out_dir.join("crunchpad.ico");
    let rc_path = out_dir.join("crunchpad.rc");
    let res_path = out_dir.join("crunchpad.res");
    let manifest_path = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("resources")
        .join("app.manifest");

    // Generate a crisp Windows 11 Notepad-inspired icon (multi-size 16/32/48)
    let ico_bytes = generate_ico();
    fs::write(&ico_path, ico_bytes).expect("failed to write icon");

    let rc_content = format!(
        "1 ICON \"{}\"\n1 24 \"{}\"\n",
        ico_path.to_string_lossy().replace('\\', "\\\\"),
        manifest_path.to_string_lossy().replace('\\', "\\\\")
    );
    fs::write(&rc_path, rc_content).expect("failed to write rc file");

    // Try rc.exe directly or locate it inside Windows Kits
    let rc_exe = find_rc_exe();
    if let Some(rc) = rc_exe {
        let status = Command::new(rc)
            .args([
                "/nologo",
                "/fo",
                res_path.to_str().unwrap(),
                rc_path.to_str().unwrap(),
            ])
            .status();
        if let Ok(s) = status {
            if s.success() && res_path.exists() {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(s) = Command::new("where").arg("rc.exe").output() {
        if s.status.success() {
            if let Some(first) = String::from_utf8_lossy(&s.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(&kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        versions.sort();
        return versions.pop();
    }
    None
}

fn render_icon_rgba(size: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;

    let set_px = |buf: &mut [u8], x: u32, y: u32, r: u8, g: u8, b: u8, a: u8| {
        if x >= size || y >= size || a == 0 {
            return;
        }
        let idx = ((y * size + x) * 4) as usize;
        let sa = a as f32 / 255.0;
        let da = buf[idx + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0 {
            return;
        }
        let blend = |src: u8, dst: u8| -> u8 {
            (((src as f32 * sa) + (dst as f32 * da * (1.0 - sa))) / out_a)
                .clamp(0.0, 255.0) as u8
        };
        buf[idx] = blend(b, buf[idx]); // BGRA for Windows BMP icon
        buf[idx + 1] = blend(g, buf[idx + 1]);
        buf[idx + 2] = blend(r, buf[idx + 2]);
        buf[idx + 3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
    };

    // Signed distance to rounded rect
    let sd_rrect = |px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> f32 {
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hw = (x1 - x0) * 0.5 - r;
        let hh = (y1 - y0) * 0.5 - r;
        let dx = (px - cx).abs() - hw;
        let dy = (py - cy).abs() - hh;
        let out = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
        let inside = dx.max(dy).min(0.0);
        out + inside - r
    };

    // Draw Notepad body (sky-cyan gradient paper with dark teal top spiral binding)
    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            // Shadow
            let d_sh = sd_rrect(px, py, s * 0.14, s * 0.15, s * 0.86, s * 0.93, s * 0.12);
            if d_sh < 1.0 {
                let a = ((0.5 - d_sh).clamp(0.0, 1.0) * 65.0) as u8;
                set_px(&mut pixels, x, y, 0, 0, 0, a);
            }

            // Main page
            let d = sd_rrect(px, py, s * 0.14, s * 0.11, s * 0.86, s * 0.89, s * 0.11);
            if d < 0.75 {
                let cov = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
                let t = (py / s).clamp(0.0, 1.0);
                // Crisp Windows 11 Notepad cyan-blue page
                let r = (120.0 + t * (28.0 - 120.0)) as u8;
                let g = (212.0 + t * (150.0 - 212.0)) as u8;
                let b = (242.0 + t * (212.0 - 242.0)) as u8;
                set_px(&mut pixels, x, y, r, g, b, cov);
            }

            // Top dark teal binding band
            if py <= s * 0.30 {
                let d_top = sd_rrect(px, py, s * 0.14, s * 0.11, s * 0.86, s * 0.33, s * 0.10);
                if d_top < 0.75 && py < s * 0.28 {
                    let cov = ((0.5 - d_top).clamp(0.0, 1.0) * 255.0) as u8;
                    set_px(&mut pixels, x, y, 22, 118, 168, cov);
                }
            }

            // Spiral rings across top
            for i in 0..4 {
                let rx = s * (0.28 + i as f32 * 0.147);
                let d_ring = sd_rrect(px, py, rx - s * 0.032, s * 0.065, rx + s * 0.032, s * 0.21, s * 0.032);
                if d_ring < 0.75 {
                    let cov = ((0.5 - d_ring).clamp(0.0, 1.0) * 255.0) as u8;
                    set_px(&mut pixels, x, y, 235, 248, 255, cov);
                }
            }

            // Three crisp horizontal notepad lines (subtle dark teal/white)
            let line_ys = [0.43, 0.56, 0.69];
            let line_ws = [0.72, 0.72, 0.56];
            for (ly, lw) in line_ys.iter().zip(line_ws.iter()) {
                let d_ln = sd_rrect(
                    px,
                    py,
                    s * 0.26,
                    s * (*ly - 0.025),
                    s * *lw,
                    s * (*ly + 0.025),
                    s * 0.025,
                );
                if d_ln < 0.75 {
                    let cov = ((0.5 - d_ln).clamp(0.0, 1.0) * 230.0) as u8;
                    set_px(&mut pixels, x, y, 255, 255, 255, cov);
                }
            }

            // Tiny Brave-style colored tab-group dots along bottom edge (subtle nod!)
            let dot_colors = [(76, 141, 246), (251, 188, 4), (242, 139, 130)];
            for (i, &(dr, dg, db)) in dot_colors.iter().enumerate() {
                let cx = s * (0.35 + i as f32 * 0.15);
                let cy = s * 0.815;
                let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - s * 0.042;
                if dist < 0.75 {
                    let cov = ((0.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                    set_px(&mut pixels, x, y, dr, dg, db, cov);
                }
            }
        }
    }

    // Flip vertically for BMP bottom-up format
    let mut flipped = vec![0u8; pixels.len()];
    let row_bytes = (size * 4) as usize;
    for y in 0..size as usize {
        let src_start = y * row_bytes;
        let dst_start = (size as usize - 1 - y) * row_bytes;
        flipped[dst_start..dst_start + row_bytes].copy_from_slice(&pixels[src_start..src_start + row_bytes]);
    }
    flipped
}

fn build_bmp_icon_image(size: u32) -> Vec<u8> {
    let mut data = Vec::new();
    let row_bytes = size * 4;
    let and_mask_row = ((size + 31) / 32) * 4;
    let img_size = row_bytes * size + and_mask_row * size;

    // BITMAPINFOHEADER (40 bytes)
    data.extend_from_slice(&40u32.to_le_bytes()); // biSize
    data.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    data.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
    data.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    data.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    data.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
    data.extend_from_slice(&img_size.to_le_bytes()); // biSizeImage
    data.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    data.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    data.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    data.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    let rgba = render_icon_rgba(size);
    data.extend_from_slice(&rgba);
    // AND mask (all 0 since alpha channel handles transparency)
    data.resize(data.len() + (and_mask_row * size) as usize, 0);
    data
}

fn generate_ico() -> Vec<u8> {
    let sizes = [16u32, 32u32, 48u32];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| build_bmp_icon_image(s)).collect();

    let mut out = Vec::new();
    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes()); // count

    let mut offset = 6 + 16 * sizes.len();
    for (i, &size) in sizes.iter().enumerate() {
        out.push(size as u8); // width
        out.push(size as u8); // height
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bit count
        out.extend_from_slice(&(images[i].len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += images[i].len();
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    out
}
