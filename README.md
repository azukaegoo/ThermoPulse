# ThermoPulse

A Raspberry Pi-based physiological and environmental monitoring system designed to support heat-risk awareness in older adults during heatwaves.

## Project Overview

ThermoPulse combines physiological signals and environmental measurements to provide real-time visualization and historical monitoring through a web application.

The project is an educational prototype and is not intended for clinical diagnosis.

## Getting Started

Clone the repository and navigate to the project root.

Start the application:

```bash
docker compose up --build
```

Access the application:

- Frontend: http://localhost:3000
- Backend health check: http://localhost:3000/api/health

Stop the application:

```bash
docker compose down
```