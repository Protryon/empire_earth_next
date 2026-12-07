@echo off
REM Launch the locally installed LLM server in the background.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_llm.ps1" %*
if errorlevel 1 pause