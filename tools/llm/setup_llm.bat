@echo off
REM Convenience wrapper: run the LLM setup (PowerShell, no Python needed).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0setup_llm.ps1" %*
if errorlevel 1 pause