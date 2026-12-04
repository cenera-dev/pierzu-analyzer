float clamp_volume(float volume, float minimum, float maximum) {
    if (volume < minimum) {
        return minimum;
    }
    if (volume > maximum) {
        return maximum;
    }
    return volume;
}
