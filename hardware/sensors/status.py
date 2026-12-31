import math

from sensors.adc import ADS7830
from sensors.thermistor import read_environment


def check_temperature():
    adc = None

    try:
        adc = ADS7830()
        reading = read_environment(adc)

        temperature = reading.get("temperature")

        return (
                isinstance(temperature, (int, float))
                and math.isfinite(temperature)
        )

    except (OSError, ValueError) as error:
        print(f"Temperature sensor unavailable: {error}")
        return False

    finally:
        if adc is not None:
            try:
                adc.close()
            except OSError as error:
                print(f"ADC cleanup error: {error}")


def get_sensor_status():
    return {
        "temperature": check_temperature(),
        "humidity": False,
        "ecg": False
    }