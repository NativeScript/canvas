use crate::types::XrError;

/// Normalize a quaternion `[x, y, z, w]`. Returns `InvalidStateError` if length is 0 or non-finite.
pub fn normalize_quat(q: [f64; 4]) -> Result<[f64; 4], XrError> {
    if !q.iter().all(|v| v.is_finite()) {
        return Err(XrError::invalid_state(
            "Quaternion contains non-finite values",
        ));
    }
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len == 0.0 || !len.is_finite() {
        return Err(XrError::invalid_state("Quaternion cannot have zero length"));
    }
    Ok([q[0] / len, q[1] / len, q[2] / len, q[3] / len])
}

/// Hamilton product of two quaternions `[x, y, z, w]`.
pub fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// Conjugate (inverse for unit quaternion) `[x, y, z, w]` -> `[-x, -y, -z, w]`.
pub fn quat_conjugate(q: [f64; 4]) -> [f64; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}

/// Rotate 3D vector `v` by unit quaternion `q = [x, y, z, w]`.
pub fn rotate_vec3(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let [qx, qy, qz, qw] = q;
    let [vx, vy, vz] = v;
    // t = 2 * cross(q.xyz, v)
    let tx = 2.0 * (qy * vz - qz * vy);
    let ty = 2.0 * (qz * vx - qx * vz);
    let tz = 2.0 * (qx * vy - qy * vx);
    // v' = v + qw * t + cross(q.xyz, t)
    [
        vx + qw * tx + (qy * tz - qz * ty),
        vy + qw * ty + (qz * tx - qx * tz),
        vz + qw * tz + (qx * ty - qy * tx),
    ]
}

/// W3C WebXR `XRRigidTransform` equivalent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidTransform {
    pub position: [f64; 3],
    pub orientation: [f64; 4],
}

impl Default for RigidTransform {
    fn default() -> Self {
        Self::identity()
    }
}

impl RigidTransform {
    pub fn identity() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            orientation: [0.0, 0.0, 0.0, 1.0],
        }
    }

    pub fn new(position: [f64; 3], orientation: [f64; 4]) -> Result<Self, XrError> {
        if !position.iter().all(|v| v.is_finite()) {
            return Err(XrError::type_error("Position contains non-finite values"));
        }
        let orientation = normalize_quat(orientation)?;
        Ok(Self {
            position,
            orientation,
        })
    }

    /// 4x4 column-major transform matrix `T * R` in `f64`.
    pub fn to_matrix_f64(&self) -> [f64; 16] {
        let [x, y, z, w] = self.orientation;
        let [px, py, pz] = self.position;

        let xx = x * x;
        let yy = y * y;
        let zz = z * z;
        let xy = x * y;
        let xz = x * z;
        let yz = y * z;
        let wx = w * x;
        let wy = w * y;
        let wz = w * z;

        [
            1.0 - 2.0 * (yy + zz),
            2.0 * (xy + wz),
            2.0 * (xz - wy),
            0.0,
            2.0 * (xy - wz),
            1.0 - 2.0 * (xx + zz),
            2.0 * (yz + wx),
            0.0,
            2.0 * (xz + wy),
            2.0 * (yz - wx),
            1.0 - 2.0 * (xx + yy),
            0.0,
            px,
            py,
            pz,
            1.0,
        ]
    }

    /// 4x4 column-major transform matrix `T * R` in `f32` (matches WebXR `Float32Array`).
    pub fn to_matrix_f32(&self) -> [f32; 16] {
        let m = self.to_matrix_f64();
        let mut out = [0.0f32; 16];
        for (dst, src) in out.iter_mut().zip(m.iter()) {
            *dst = *src as f32;
        }
        out
    }

    /// Inverse rigid transform `T^-1`.
    pub fn inverse(&self) -> Self {
        let q_inv = quat_conjugate(self.orientation);
        let neg_p = [-self.position[0], -self.position[1], -self.position[2]];
        let p_inv = rotate_vec3(q_inv, neg_p);
        Self {
            position: p_inv,
            orientation: q_inv,
        }
    }

    /// Composition `self * other`.
    pub fn mul(&self, other: &Self) -> Self {
        let rotated = rotate_vec3(self.orientation, other.position);
        let position = [
            self.position[0] + rotated[0],
            self.position[1] + rotated[1],
            self.position[2] + rotated[2],
        ];
        let orientation = normalize_quat(quat_mul(self.orientation, other.orientation))
            .unwrap_or([0.0, 0.0, 0.0, 1.0]);
        Self {
            position,
            orientation,
        }
    }
}

/// The shortest turn from -z, where rays point, to `direction`.
pub fn facing(direction: [f64; 3]) -> [f64; 4] {
    let [x, y, z] = direction;
    let length = (x * x + y * y + z * z).sqrt();
    // cross(-z, d) and 1 + dot(-z, d). Straight back has no shortest turn: any half turn will do.
    normalize_quat([y / length, -x / length, 0.0, 1.0 - z / length]).unwrap_or([0.0, 1.0, 0.0, 0.0])
}

/// Column-major OpenGL / WebXR NDC `[-1, 1]` symmetric perspective projection matrix.
pub fn perspective_symmetric(vfov_rad: f64, aspect: f64, near: f64, far: f64) -> [f64; 16] {
    let vfov = vfov_rad.clamp(0.01, std::f64::consts::PI - 0.01);
    let aspect = if aspect.is_finite() && aspect > 0.0 {
        aspect
    } else {
        1.0
    };
    let near = if near.is_finite() && near > 0.0 {
        near
    } else {
        0.1
    };
    let f = 1.0 / (vfov * 0.5).tan();

    let (m10, m14) = if far.is_infinite() || far <= near {
        (-1.0, -2.0 * near)
    } else {
        let nf = 1.0 / (near - far);
        ((far + near) * nf, 2.0 * far * near * nf)
    };

    [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        m10,
        -1.0,
        0.0,
        0.0,
        m14,
        0.0,
    ]
}

/// `projection` with WebGL's depth range, -1 to 1, between `near` and `far`.
pub fn with_depth_range(mut projection: [f64; 16], near: f64, far: f64) -> [f64; 16] {
    let (scale, offset) = if far.is_infinite() {
        (-1.0, -2.0 * near)
    } else {
        (
            -(far + near) / (far - near),
            -2.0 * far * near / (far - near),
        )
    };
    projection[10] = scale;
    projection[14] = offset;
    projection
}

/// From WebGL's depth range, -1 to 1, to WebGPU's, 0 to 1.
pub fn depth_from_zero(mut projection: [f64; 16]) -> [f64; 16] {
    for column in 0..4 {
        let z = column * 4 + 2;
        projection[z] = (projection[z] + projection[z + 1]) / 2.0;
    }
    projection
}

/// Column-major OpenGL / WebXR NDC `[-1, 1]` asymmetric frustum perspective projection matrix
/// from OpenXR signed FOV angles in radians (`angle_left < 0 < angle_right`, `angle_down < 0 < angle_up`).
pub fn perspective_asymmetric(
    angle_left: f64,
    angle_right: f64,
    angle_up: f64,
    angle_down: f64,
    near: f64,
    far: f64,
) -> [f64; 16] {
    let tan_left = angle_left.tan();
    let tan_right = angle_right.tan();
    let tan_up = angle_up.tan();
    let tan_down = angle_down.tan();

    let tan_width = tan_right - tan_left;
    let tan_height = tan_up - tan_down;
    let near = if near.is_finite() && near > 0.0 {
        near
    } else {
        0.1
    };

    if tan_width.abs() < 1e-9 || tan_height.abs() < 1e-9 {
        return perspective_symmetric(std::f64::consts::FRAC_PI_2, 1.0, near, far);
    }

    let (m10, m14) = if far.is_infinite() || far <= near {
        (-1.0, -2.0 * near)
    } else {
        let diff = far - near;
        (-(far + near) / diff, -(2.0 * far * near) / diff)
    };

    [
        2.0 / tan_width,
        0.0,
        0.0,
        0.0,
        0.0,
        2.0 / tan_height,
        0.0,
        0.0,
        (tan_right + tan_left) / tan_width,
        (tan_up + tan_down) / tan_height,
        m10,
        -1.0,
        0.0,
        0.0,
        m14,
        0.0,
    ]
}
