// The same spring as the Windows app (native/Engine/Spring.h): exact steps, so the motion is identical at
// any refresh rate and can turn around half way without a jump. Plain JavaScript, tested on its own.
export class Spring {
    constructor(value) {
        this.value = this.target = value;
        this.velocity = 0;
    }

    step(dt, omega, damping) {
        const x = this.value - this.target, v = this.velocity;
        if (damping >= 0.999) {
            const decay = Math.exp(-omega * dt), c = v + omega * x;
            this.value = this.target + (x + c * dt) * decay;
            this.velocity = (v - omega * c * dt) * decay;
            return;
        }
        const wd = omega * Math.sqrt(1 - damping * damping), decay = Math.exp(-damping * omega * dt);
        const b = (v + damping * omega * x) / wd, s = Math.sin(wd * dt), c = Math.cos(wd * dt);
        this.value = this.target + decay * (x * c + b * s);
        this.velocity = decay * (v * c - (damping * omega * b + x * wd) * s);
    }

    settled(distance, speed) {
        return Math.abs(this.value - this.target) < distance && Math.abs(this.velocity) < speed;
    }
}

export function tune(ms, style) {
    const seconds = Math.max(40, ms) / 1000;
    if (style === 'bounce')
        return [10.5 / seconds, 0.72];
    return [(style === 'snappy' ? 12 : 9) / seconds, 1];
}

// How far a window travels to leave its monitor by one side. The frame is what is seen; the buffer adds its shadow.
export function travel(side, monitor, frame, buffer, visiblePixels) {
    const box = visiblePixels > 0 ? frame : buffer;
    switch (side) {
    case 'left': return [-(box.x + box.width - monitor.x - visiblePixels), 0];
    case 'right': return [monitor.x + monitor.width - box.x - visiblePixels, 0];
    case 'top': return [0, -(box.y + box.height - monitor.y - visiblePixels)];
    default: return [0, monitor.y + monitor.height - box.y - visiblePixels];
    }
}

export const COLORS = {
    Cyan: '0,229,255', Violet: '157,92,255', Magenta: '255,61,174', Lime: '124,255,79', Orange: '255,138,31',
    Red: '255,59,78', Gold: '232,184,74', Silver: '220,226,233', Ice: '181,219,255', Mint: '97,240,218',
    Lavender: '196,170,255', Peach: '255,164,96', Coral: '255,122,112',
};
