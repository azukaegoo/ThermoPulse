import math
import time
import json

from datetime import datetime, timezone
from sensors.adc import ADS7830


def calculate_temperature(raw_value):

    if not 0 < raw_value < 255:
        raise ValueError("Invalid thermistor reading")

    resistance = 10000 * raw_value / (255 - raw_value)

    temperature_kelvin = 1 / (
            1 / 298.15 +
            math.log(resistance / 10000) / 3950
    )

    return temperature_kelvin - 273.15


def read_environment(adc):

    raw_value = adc.read(0)

    return {
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "temperature": round(
            calculate_temperature(raw_value), 2
        ),
        "humidity": None
    }


def main():

    adc = ADS7830()

    try:
        while True:
            try:
                reading = read_environment(adc)
                print(json.dumps(reading), flush=True)

            except (ValueError, OSError) as error:
                print(f"Sensor error: {error}")

            time.sleep(2)

    except KeyboardInterrupt:
        print("Monitoring stopped.")

    finally:
        adc.close()

if __name__ == "__main__":
    main()