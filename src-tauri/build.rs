/*
-------------------------------------------------------------------------------
Name:     src-tauri/build.rs
Purpose:  Script de compilación de Tauri (genera el contexto de la app).
Version:  v0.0.1
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

/**
 * @brief  Prepara los recursos de Tauri antes de compilar.
 */
fn main() {
    tauri_build::build()
}
