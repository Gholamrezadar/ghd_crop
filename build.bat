@echo off
if "%~1"=="--run" (
  cargo run
) else if "%~1"=="--release" (
  cargo build --release
) else if "%~1"=="--debug" (
  cargo build
) else if "%~1"=="" (
  cargo build
) else (
  echo Usage: build.bat [--run^|--release^|--debug]
  exit /b 2
)
exit /b %errorlevel%
