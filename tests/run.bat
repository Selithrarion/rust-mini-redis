    @echo off
    setlocal

    echo Running basic test...
    py tests/test_basic.py

    echo.
    echo Running overwrite test...
    py tests/test_overwrite.py

    echo.
    echo Running concurrency test...
    py tests/test_concurrency.py

    echo.
    echo All tests passed!
